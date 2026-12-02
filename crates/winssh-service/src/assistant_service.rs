//! 智能助手对话服务：多会话（对话）、多主机绑定与消息的增删查。
//!
//! 约定和 [`crate::SnippetService`] 一致：数据库是正本，界面持有
//! 快照；错误一律 [`anyhow::Result`] 抛给调用方决定要不要弹通知；真正的库
//! 操作经由 [`crate::db::run`] 跑在数据层 runtime 上。
//!
//! 供应商配置不在这里 —— 那是应用级偏好，归
//! [`crate::SettingService`]（`settings` 表一行 JSON）。
//!
//! 消息上贴的图单独一张表（`ai_images`），这里负责两边对上：追加时和消息
//! 同一个事务落下，读消息时一次把整段对话的图读回来、按消息挂好。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, anyhow};
use gpui_kit::SharedString;
use rust_i18n::t;
use sea_orm::{ActiveValue::Set, DatabaseConnection, TransactionTrait as _};

use crate::{
    assistant::{
        BoundHost, ChatImage, ChatMessage, ChatRole, CommandStatus, Conversation, MessageBody,
        ThinkingEffort, TransferCard,
        transfer::{direction_from_str, direction_str},
    },
    db::{
        self,
        entities::{ai_conversation, ai_conversation_host, ai_image, ai_message},
    },
    repository::AssistantRepository,
};

/// 消息 `kind` 列的五档。
const KIND_TEXT: &str = "text";
const KIND_REASONING: &str = "reasoning";
const KIND_COMMAND: &str = "command";
const KIND_TRANSFER: &str = "transfer";
const KIND_HOST_BINDING: &str = "host_binding";

/// 传输卡片在 `content` 列里的那一串 JSON。
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct TransferContent {
    #[serde(default)]
    source: String,
    #[serde(default)]
    destination: String,
    #[serde(default)]
    files: usize,
    #[serde(default)]
    bytes: u64,
}

/// 标题最多留多少个字符：取自第一条提问，够认出这段对话就行。
const TITLE_CHARS: usize = 40;

/// 智能助手对话的业务入口。廉价克隆：界面各处各拿一份，共享同一条连接。
#[derive(Clone)]
pub struct AssistantService {
    repo: AssistantRepository,
    db: DatabaseConnection,
}

impl AssistantService {
    /// 接上应用那一座库（[`db::app`]）—— 和主机、保险箱是同一条连接。
    pub fn open() -> Self {
        Self {
            repo: AssistantRepository,
            db: db::app().conn.clone(),
        }
    }

    /// 内存库：测试用的独立一座。
    #[cfg(any(test, feature = "test-support"))]
    async fn in_memory() -> Result<Self> {
        Ok(Self {
            repo: AssistantRepository,
            db: db::connect(None).await?,
        })
    }

    /// 同上，但同步。理由见 [`crate::SnippetService::in_memory_blocking`]。
    #[cfg(any(test, feature = "test-support"))]
    pub fn in_memory_blocking() -> Self {
        db::runtime()
            .block_on(Self::in_memory())
            .expect("初始化内存数据库失败")
    }

    /// 为新会话生成唯一 id（供界面在落库前即挂入并发运行表，避免建档窗口期的 key 漂移）。
    pub fn new_conversation_id() -> SharedString {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        format!("chat-{}-{seq}", nanos()).into()
    }

    /// 全部对话（含无主机纯对话与多主机对话），置顶在前、最近动过的在前，
    /// 每条附带它绑定的 0..N 台主机列表。
    pub async fn list_conversations(&self) -> Result<Vec<Conversation>> {
        let this = self.clone();
        db::run(async move {
            let rows = this.repo.load_all_conversations(&this.db).await?;
            let host_rows = this.repo.load_all_conversation_hosts(&this.db).await?;
            let live_names: HashMap<String, String> = this
                .repo
                .load_host_names(&this.db)
                .await
                .unwrap_or_default()
                .into_iter()
                .collect();

            let mut bound_map: HashMap<String, Vec<BoundHost>> = HashMap::new();
            for item in host_rows {
                let display_name = live_names
                    .get(&item.host_id)
                    .filter(|name| !name.is_empty())
                    .cloned()
                    .or_else(|| (!item.host_name.is_empty()).then_some(item.host_name))
                    .unwrap_or_else(|| item.host_id.clone());
                bound_map
                    .entry(item.conversation_id)
                    .or_default()
                    .push(BoundHost::new(item.host_id, display_name));
            }

            Ok(rows
                .into_iter()
                .map(|row| {
                    let hosts = bound_map.remove(&row.id).unwrap_or_default();
                    Conversation {
                        id: row.id.into(),
                        title: row.title.into(),
                        hosts,
                        pinned: row.pinned != 0,
                        updated_at: row.updated_at.into(),
                        model_id: row.model_id.into(),
                        effort: ThinkingEffort::parse(&row.thinking_effort),
                    }
                })
                .collect())
        })
        .await
    }

    /// 新开一段对话并绑定 `hosts`（0..N 台），标题取自第一条提问的开头。
    pub async fn create_conversation(
        &self,
        first_prompt: &str,
        hosts: &[BoundHost],
        model_id: &str,
        effort: Option<ThinkingEffort>,
    ) -> Result<Conversation> {
        let id = Self::new_conversation_id();
        self.create_conversation_with_id(id, first_prompt, hosts, model_id, effort)
            .await
    }

    /// 同 [`Self::create_conversation`]，但使用调用方预先分配的 `id`。
    pub async fn create_conversation_with_id(
        &self,
        id: SharedString,
        first_prompt: &str,
        hosts: &[BoundHost],
        model_id: &str,
        effort: Option<ThinkingEffort>,
    ) -> Result<Conversation> {
        let this = self.clone();
        let title = conversation_title(first_prompt);
        let hosts = dedup_hosts(hosts);
        let model_id = model_id.to_owned();
        db::run(async move {
            let now = timestamp();
            let host_models = to_host_models(id.as_ref(), &hosts);
            let txn = this.db.begin().await?;
            this.repo
                .insert_conversation(
                    &txn,
                    ai_conversation::ActiveModel {
                        id: Set(id.to_string()),
                        title: Set(title.to_string()),
                        host_id: Set(String::new()),
                        pinned: Set(0),
                        model_id: Set(model_id.clone()),
                        thinking_effort: Set(effort_str(effort).to_owned()),
                        created_at: Set(now.clone()),
                        updated_at: Set(now.clone()),
                    },
                )
                .await?;
            this.repo
                .replace_conversation_hosts(&txn, id.as_ref(), host_models)
                .await?;
            txn.commit().await?;
            Ok(Conversation {
                id,
                title,
                hosts,
                pinned: false,
                updated_at: now.into(),
                model_id: model_id.into(),
                effort,
            })
        })
        .await
    }

    /// 更新一段对话绑定的主机集合（0..N 台）。不改 `updated_at`，免得列表跳序。
    pub async fn set_conversation_hosts(&self, id: &str, hosts: &[BoundHost]) -> Result<()> {
        let this = self.clone();
        let id = id.to_owned();
        let hosts = dedup_hosts(hosts);
        db::run(async move {
            let txn = this.db.begin().await?;
            if !this.repo.conversation_exists(&txn, &id).await? {
                return Err(anyhow!("{}", t!("assistant.missing_conversation")));
            }
            let models = to_host_models(&id, &hosts);
            this.repo
                .replace_conversation_hosts(&txn, &id, models)
                .await?;
            txn.commit().await?;
            Ok(())
        })
        .await
    }

    /// 切换一段对话的置顶状态。
    pub async fn set_conversation_pinned(&self, id: &str, pinned: bool) -> Result<()> {
        let this = self.clone();
        let id = id.to_owned();
        db::run(async move {
            if !this
                .repo
                .update_conversation_pinned(&this.db, &id, pinned)
                .await?
            {
                return Err(anyhow!("{}", t!("assistant.missing_conversation")));
            }
            Ok(())
        })
        .await
    }

    /// 换掉一段对话用的模型与思考强度（输入框上那两颗键）。
    pub async fn set_conversation_model(
        &self,
        id: &str,
        model_id: &str,
        effort: Option<ThinkingEffort>,
    ) -> Result<()> {
        let this = self.clone();
        let id = id.to_owned();
        let model_id = model_id.to_owned();
        db::run(async move {
            if !this
                .repo
                .update_conversation_model(&this.db, &id, &model_id, effort_str(effort))
                .await?
            {
                return Err(anyhow!("{}", t!("assistant.missing_conversation")));
            }
            Ok(())
        })
        .await
    }

    /// 改掉一段对话的标题（自动生成的简短标题回写）。
    pub async fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        let this = self.clone();
        let id = id.to_owned();
        let title = title.to_owned();
        db::run(async move {
            if !this
                .repo
                .update_conversation_title(&this.db, &id, &title)
                .await?
            {
                return Err(anyhow!("{}", t!("assistant.missing_conversation")));
            }
            Ok(())
        })
        .await
    }

    /// 删除一段对话，消息与绑定主机连带删掉。
    pub async fn delete_conversation(&self, id: &str) -> Result<()> {
        let this = self.clone();
        let id = id.to_owned();
        db::run(async move {
            if !this.repo.delete_conversation(&this.db, &id).await? {
                return Err(anyhow!("{}", t!("assistant.missing_conversation")));
            }
            Ok(())
        })
        .await
    }

    /// 一段对话的全部消息，先来的在前，贴着的图挂回各自的消息上。
    pub async fn messages(&self, conversation_id: &str) -> Result<Vec<ChatMessage>> {
        let this = self.clone();
        let conversation_id = conversation_id.to_owned();
        db::run(async move {
            let rows = this.repo.load_messages(&this.db, &conversation_id).await?;
            let mut images: HashMap<String, Vec<ChatImage>> = HashMap::new();
            for row in this.repo.load_images(&this.db, &conversation_id).await? {
                let Some(image) = ChatImage::from_stored(
                    &row.media_type,
                    row.data,
                    u32::try_from(row.width).unwrap_or_default(),
                    u32::try_from(row.height).unwrap_or_default(),
                ) else {
                    continue;
                };
                images.entry(row.message_id).or_default().push(image);
            }
            Ok(rows
                .into_iter()
                .map(|row| {
                    let images = images.remove(&row.id).unwrap_or_default();
                    hydrate(row, images)
                })
                .collect())
        })
        .await
    }

    /// 追加一条消息并把对话的"最近动过"推到现在。返回带 id 的完整记录。
    pub async fn append_message(
        &self,
        conversation_id: &str,
        role: ChatRole,
        body: MessageBody,
    ) -> Result<ChatMessage> {
        let this = self.clone();
        let conversation_id = conversation_id.to_owned();
        db::run(async move {
            let id: SharedString = format!("msg-{}", nanos()).into();
            let now = timestamp();
            let mut images = Vec::new();
            let mut model = ai_message::ActiveModel {
                id: Set(id.to_string()),
                conversation_id: Set(conversation_id.clone()),
                role: Set(role.as_str().to_owned()),
                kind: Set(KIND_TEXT.to_owned()),
                content: Set(String::new()),
                command: Set(String::new()),
                output: Set(String::new()),
                session: Set(String::new()),
                status: Set(String::new()),
                created_at: Set(now.clone()),
                tokens_per_sec: Set(None),
                model: Set(String::new()),
            };
            match &body {
                MessageBody::Text {
                    text,
                    images: attached,
                    tokens_per_sec,
                    model: speaker,
                } => {
                    model.content = Set(text.to_string());
                    model.tokens_per_sec = Set(tokens_per_sec.map(f64::from));
                    model.model = Set(speaker.as_deref().unwrap_or_default().to_owned());
                    images = attached
                        .iter()
                        .enumerate()
                        .map(|(position, image)| ai_image::ActiveModel {
                            id: Set(format!("{id}-img-{position}")),
                            message_id: Set(id.to_string()),
                            position: Set(position as i32),
                            media_type: Set(image.media_type().to_owned()),
                            width: Set(image.width() as i32),
                            height: Set(image.height() as i32),
                            data: Set(image.bytes().to_vec()),
                        })
                        .collect();
                }
                MessageBody::Reasoning { text } => {
                    model.kind = Set(KIND_REASONING.to_owned());
                    model.content = Set(text.to_string());
                }
                MessageBody::Command {
                    command,
                    session,
                    output,
                    status,
                } => {
                    model.kind = Set(KIND_COMMAND.to_owned());
                    model.command = Set(command.to_string());
                    model.session = Set(session.to_string());
                    model.output = Set(output.to_string());
                    model.status = Set(status.as_str().to_owned());
                }
                MessageBody::Transfer(card) => {
                    model.kind = Set(KIND_TRANSFER.to_owned());
                    model.command = Set(direction_str(card.direction).to_owned());
                    model.session = Set(card.session.to_string());
                    model.status = Set(card.status.as_str().to_owned());
                    model.output = Set(card.error.to_string());
                    model.content = Set(serde_json::to_string(&TransferContent {
                        source: card.source.to_string(),
                        destination: card.destination.to_string(),
                        files: card.files,
                        bytes: card.bytes,
                    })?);
                }
                MessageBody::HostBinding { hosts } => {
                    model.kind = Set(KIND_HOST_BINDING.to_owned());
                    let names: Vec<&str> = hosts.iter().map(SharedString::as_ref).collect();
                    model.content = Set(serde_json::to_string(&names)?);
                }
            }
            let txn = this.db.begin().await?;
            this.repo.insert_message(&txn, model).await?;
            this.repo.insert_images(&txn, images).await?;
            this.repo
                .touch_conversation(&txn, &conversation_id, &now)
                .await?;
            txn.commit().await?;
            Ok(ChatMessage { id, role, body })
        })
        .await
    }
}

/// 按 id 去重并保序，过滤空 id。
fn dedup_hosts(hosts: &[BoundHost]) -> Vec<BoundHost> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(hosts.len());
    for host in hosts {
        if host.id.is_empty() || !seen.insert(host.id.clone()) {
            continue;
        }
        let name = if host.name.is_empty() {
            host.id.clone()
        } else {
            host.name.clone()
        };
        out.push(BoundHost::new(host.id.clone(), name));
    }
    out
}

fn to_host_models(
    conversation_id: &str,
    hosts: &[BoundHost],
) -> Vec<ai_conversation_host::ActiveModel> {
    hosts
        .iter()
        .enumerate()
        .map(|(position, host)| ai_conversation_host::ActiveModel {
            conversation_id: Set(conversation_id.to_owned()),
            host_id: Set(host.id.to_string()),
            host_name: Set(host.name.to_string()),
            position: Set(position as i32),
        })
        .collect()
}

/// 一行数据（连同挂在它上面的图）翻成领域模型。
fn hydrate(row: ai_message::Model, images: Vec<ChatImage>) -> ChatMessage {
    let body = match row.kind.as_str() {
        KIND_COMMAND => MessageBody::Command {
            command: row.command.into(),
            session: row.session.into(),
            output: row.output.into(),
            status: CommandStatus::from_str_or_default(&row.status),
        },
        KIND_TRANSFER => {
            let content: TransferContent = serde_json::from_str(&row.content).unwrap_or_default();
            MessageBody::Transfer(TransferCard {
                direction: direction_from_str(&row.command),
                session: row.session.into(),
                source: content.source.into(),
                destination: content.destination.into(),
                status: CommandStatus::from_str_or_default(&row.status),
                files: content.files,
                bytes: content.bytes,
                error: row.output.into(),
            })
        }
        KIND_REASONING => MessageBody::Reasoning {
            text: row.content.into(),
        },
        KIND_HOST_BINDING => {
            let names: Vec<String> = serde_json::from_str(&row.content).unwrap_or_default();
            MessageBody::HostBinding {
                hosts: names.into_iter().map(Into::into).collect(),
            }
        }
        // 认不出的档按一段话读回：别的版本多出来的东西，至少还看得见字。
        _ => MessageBody::Text {
            text: row.content.into(),
            images,
            tokens_per_sec: row.tokens_per_sec.map(|speed| speed as f32),
            model: (!row.model.is_empty()).then(|| row.model.into()),
        },
    };
    ChatMessage {
        id: row.id.into(),
        role: ChatRole::from_str_or_default(&row.role),
        body,
    }
}

/// 思考强度在 `thinking_effort` 列里的写法；没挑过是空串。
fn effort_str(effort: Option<ThinkingEffort>) -> &'static str {
    effort.map(|effort| effort.as_str()).unwrap_or_default()
}

/// 第一条提问的开头当标题；空白提问给个兜底名。
fn conversation_title(first_prompt: &str) -> SharedString {
    let line = first_prompt
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.is_empty() {
        return t!("assistant.untitled").into();
    }
    if line.chars().count() <= TITLE_CHARS {
        return line.to_owned().into();
    }
    let mut title: String = line.chars().take(TITLE_CHARS).collect();
    title.push('…');
    title.into()
}

/// 现在几点，`YYYY-MM-DD HH:MM:SS`，本地时区。
fn timestamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 纳秒时间戳，id 的兜底部分。
fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "tests/service/assistant_service.rs"]
mod tests;
