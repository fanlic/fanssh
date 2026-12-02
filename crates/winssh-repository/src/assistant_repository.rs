//! `ai_conversations`、`ai_conversation_hosts`、`ai_messages` 与 `ai_images`
//! 四张表的纯数据访问。

use sea_orm::{
    ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect as _,
    QueryTrait as _, sea_query::Expr,
};

use winssh_db::entities::{ai_conversation, ai_conversation_host, ai_image, ai_message, host};

/// 智能助手对话的数据操作。无状态，廉价克隆。
#[derive(Clone, Default)]
pub struct AssistantRepository;

impl AssistantRepository {
    /// 全部对话：置顶在前，其次最近动过的在前，同一秒按 id 兜底保证顺序稳定。
    pub async fn load_all_conversations(
        &self,
        conn: &impl ConnectionTrait,
    ) -> Result<Vec<ai_conversation::Model>, DbErr> {
        ai_conversation::Entity::find()
            .order_by_desc(ai_conversation::Column::Pinned)
            .order_by_desc(ai_conversation::Column::UpdatedAt)
            .order_by_desc(ai_conversation::Column::Id)
            .all(conn)
            .await
    }

    /// 所有对话绑定的主机关联行，按对话与添加顺序排列。
    pub async fn load_all_conversation_hosts(
        &self,
        conn: &impl ConnectionTrait,
    ) -> Result<Vec<ai_conversation_host::Model>, DbErr> {
        ai_conversation_host::Entity::find()
            .order_by_asc(ai_conversation_host::Column::ConversationId)
            .order_by_asc(ai_conversation_host::Column::Position)
            .all(conn)
            .await
    }

    /// 读一遍当前主机表里的 `(id, name)`，供展示层用最新主机名覆盖旧快照。
    pub async fn load_host_names(
        &self,
        conn: &impl ConnectionTrait,
    ) -> Result<Vec<(String, String)>, DbErr> {
        let rows = host::Entity::find().all(conn).await?;
        Ok(rows.into_iter().map(|row| (row.id, row.name)).collect())
    }

    /// 整批替换某段对话绑定的主机列表。
    pub async fn replace_conversation_hosts(
        &self,
        conn: &impl ConnectionTrait,
        conversation_id: &str,
        hosts: Vec<ai_conversation_host::ActiveModel>,
    ) -> Result<(), DbErr> {
        ai_conversation_host::Entity::delete_many()
            .filter(ai_conversation_host::Column::ConversationId.eq(conversation_id))
            .exec(conn)
            .await?;
        if !hosts.is_empty() {
            ai_conversation_host::Entity::insert_many(hosts)
                .exec(conn)
                .await?;
        }
        Ok(())
    }

    /// 插入一段对话，主键（id）必须已经填好。
    pub async fn insert_conversation(
        &self,
        conn: &impl ConnectionTrait,
        conversation: ai_conversation::ActiveModel,
    ) -> Result<(), DbErr> {
        ai_conversation::Entity::insert(conversation)
            .exec(conn)
            .await?;
        Ok(())
    }

    /// 把一段对话的"最近动过"推到 `now`。对话不存在时静默返回 ——
    /// 追加消息的那一步已经因外键先报过错了。
    pub async fn touch_conversation(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
        now: &str,
    ) -> Result<(), DbErr> {
        ai_conversation::Entity::update_many()
            .col_expr(ai_conversation::Column::UpdatedAt, Expr::value(now))
            .filter(ai_conversation::Column::Id.eq(id))
            .exec(conn)
            .await?;
        Ok(())
    }

    /// 换掉一段对话记着的模型与思考强度。不动"最近动过" —— 换个模型不是
    /// 说了一句话，对话列表的先后不该跟着跳。返回是否真的改了一行。
    pub async fn update_conversation_model(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
        model_id: &str,
        thinking_effort: &str,
    ) -> Result<bool, DbErr> {
        let result = ai_conversation::Entity::update_many()
            .col_expr(ai_conversation::Column::ModelId, Expr::value(model_id))
            .col_expr(
                ai_conversation::Column::ThinkingEffort,
                Expr::value(thinking_effort),
            )
            .filter(ai_conversation::Column::Id.eq(id))
            .exec(conn)
            .await?;
        Ok(result.rows_affected == 1)
    }

    /// 改掉一段对话的标题（例如首轮提问后由模型归纳出的简短标题）。不动"最近
    /// 动过" —— 补齐标题不是新说了一句话，对话列表的先后不该跟着跳。返回是否
    /// 真的改了一行。
    pub async fn update_conversation_title(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
        title: &str,
    ) -> Result<bool, DbErr> {
        let result = ai_conversation::Entity::update_many()
            .col_expr(ai_conversation::Column::Title, Expr::value(title))
            .filter(ai_conversation::Column::Id.eq(id))
            .exec(conn)
            .await?;
        Ok(result.rows_affected == 1)
    }

    /// 切换一段对话的置顶位。不动"最近动过"。返回是否真的改了一行。
    pub async fn update_conversation_pinned(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
        pinned: bool,
    ) -> Result<bool, DbErr> {
        let result = ai_conversation::Entity::update_many()
            .col_expr(
                ai_conversation::Column::Pinned,
                Expr::value(if pinned { 1 } else { 0 }),
            )
            .filter(ai_conversation::Column::Id.eq(id))
            .exec(conn)
            .await?;
        Ok(result.rows_affected == 1)
    }

    /// 确认对话存在。
    pub async fn conversation_exists(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
    ) -> Result<bool, DbErr> {
        Ok(ai_conversation::Entity::find_by_id(id)
            .one(conn)
            .await?
            .is_some())
    }

    /// 删除一段对话，消息与绑定主机由外键连带删掉。返回是否真的删了一行。
    pub async fn delete_conversation(
        &self,
        conn: &impl ConnectionTrait,
        id: &str,
    ) -> Result<bool, DbErr> {
        let result = ai_conversation::Entity::delete_by_id(id).exec(conn).await?;
        Ok(result.rows_affected == 1)
    }

    /// 一段对话的全部消息，先来的在前。
    pub async fn load_messages(
        &self,
        conn: &impl ConnectionTrait,
        conversation_id: &str,
    ) -> Result<Vec<ai_message::Model>, DbErr> {
        ai_message::Entity::find()
            .filter(ai_message::Column::ConversationId.eq(conversation_id))
            .order_by_asc(ai_message::Column::CreatedAt)
            .order_by_asc(ai_message::Column::Id)
            .all(conn)
            .await
    }

    /// 追加一条消息，主键与 `conversation_id` 必须已经填好。
    pub async fn insert_message(
        &self,
        conn: &impl ConnectionTrait,
        message: ai_message::ActiveModel,
    ) -> Result<(), DbErr> {
        ai_message::Entity::insert(message).exec(conn).await?;
        Ok(())
    }

    /// 一段对话里所有消息贴着的图，按消息、再按消息内的先后排。
    pub async fn load_images(
        &self,
        conn: &impl ConnectionTrait,
        conversation_id: &str,
    ) -> Result<Vec<ai_image::Model>, DbErr> {
        let messages = ai_message::Entity::find()
            .select_only()
            .column(ai_message::Column::Id)
            .filter(ai_message::Column::ConversationId.eq(conversation_id))
            .into_query();
        ai_image::Entity::find()
            .filter(ai_image::Column::MessageId.in_subquery(messages))
            .order_by_asc(ai_image::Column::MessageId)
            .order_by_asc(ai_image::Column::Position)
            .all(conn)
            .await
    }

    /// 追加一批图，主键与 `message_id` 必须已经填好。空的一批什么都不做
    /// （`insert_many` 收到空列表会报错）。
    pub async fn insert_images(
        &self,
        conn: &impl ConnectionTrait,
        images: Vec<ai_image::ActiveModel>,
    ) -> Result<(), DbErr> {
        if images.is_empty() {
            return Ok(());
        }
        ai_image::Entity::insert_many(images).exec(conn).await?;
        Ok(())
    }
}
