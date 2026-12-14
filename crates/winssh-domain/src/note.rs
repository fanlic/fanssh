//! 笔记的数据模型。
//!
//! 一条**笔记**（[`Note`]）是一段记下来的文字，归在一个**分类**（[`NoteCategory`]）
//! 里，可以带几个**标签**。它和主机、会话都没有关系：笔记是"这件事我记着"，
//! 不属于哪台机器，也不跟着哪条终端走 —— 所以它进侧边栏（全局），不进右栏
//! 的会话工具（[`crate::session`] 那一档）。
//!
//! 和命令片段（[`crate::snippet`]）同构但更简单：片段要"发送"到会话，
//! 笔记只在本机读写，没有参数、没有发送动作。搜索同样是名称、正文、标签
//! 任意一处命中，分类不参与（它有自己那一排筛选片）。
//!
//! 这个文件只描述笔记本身与几条纯规则（分类的编解码、搜索、标签编解码），
//! 落库归 `winssh_service::NoteService`，界面归根包的 `NotesView`。

use gpui_kit::SharedString;
use rust_i18n::t;

/// 笔记的分类，固定四档，和片段同理：筛选片要的是一份**稳定**的清单，
/// 跟着数据长出来的话，手打错一个字就多出一格。落库存字符串，读回按小写匹配。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteCategory {
    /// 通用随手记。
    #[default]
    General,
    /// 某台机器 / 某个环境的账号、地址、端口等备忘。
    Server,
    /// 命令、配置项、操作步奏。
    Command,
    /// 问题排查与解决办法。
    Troubleshooting,
}

impl NoteCategory {
    /// 自左向右的顺序，也是筛选片与下拉的顺序。
    pub const ALL: [Self; 4] = [
        Self::General,
        Self::Server,
        Self::Command,
        Self::Troubleshooting,
    ];

    /// 落库用的那个词。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Server => "server",
            Self::Command => "command",
            Self::Troubleshooting => "troubleshooting",
        }
    }

    /// 界面上的名字。
    pub fn label(&self) -> SharedString {
        match self {
            Self::General => t!("note.category_general"),
            Self::Server => t!("note.category_server"),
            Self::Command => t!("note.category_command"),
            Self::Troubleshooting => t!("note.category_troubleshooting"),
        }
        .into()
    }

    /// 这一档在 [`Self::ALL`] 里的下标，给下拉定初值。
    pub fn index(&self) -> usize {
        Self::ALL
            .iter()
            .position(|candidate| candidate == self)
            .unwrap_or_default()
    }

    /// 下拉里第几项，越界按缺省档算。
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// 从库里那一列读回来。认不出的按缺省档算 ——
    /// 一条读不懂的旧记录不该让整份笔记列表打不开。
    pub fn from_str_or_default(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "server" | "host" => Self::Server,
            "command" | "cmd" | "shell" => Self::Command,
            "troubleshooting" | "troubleshoot" | "debug" => Self::Troubleshooting,
            _ => Self::General,
        }
    }
}

/// 一条笔记。
#[derive(Clone, Debug)]
pub struct Note {
    pub id: SharedString,
    /// 标题，例如 `生产环境的 Redis 地址`。
    pub title: SharedString,
    pub category: NoteCategory,
    /// 正文，可以多行。
    pub body: SharedString,
    pub tags: Vec<SharedString>,
}

impl Note {
    /// 卡片上那一行正文预览：第一行，后面还有内容时缀一个省略号。
    /// 卡片只有一行的位置，多行正文的第二行往后正是它和一条短笔记的区别。
    pub fn preview(&self) -> SharedString {
        let mut lines = self.body.lines();
        let first = lines.next().unwrap_or_default().trim_end();
        match lines.next().is_some() {
            true => format!("{first} …").into(),
            false => SharedString::from(first.to_string()),
        }
    }

    /// 搜索框匹配：标题、正文、标签，任意一处命中就算，不分大小写。
    /// 分类不参与匹配：它有自己那一排筛选片。
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let hay = [&self.title, &self.body];
        hay.iter()
            .any(|field| field.to_lowercase().contains(&query))
            || self
                .tags
                .iter()
                .any(|tag| tag.to_lowercase().contains(&query))
    }
}

/// 待入库的一条笔记：除 id 与两个时间戳之外的全部字段。
/// id 与时间戳由服务层在落库时分配。
#[derive(Clone, Debug, Default)]
pub struct NoteDraft {
    pub title: String,
    pub category: NoteCategory,
    pub body: String,
    pub tags: Vec<String>,
}

/// 把标签写成 `notes.tags` 那一列。JSON 编码 —— 和
/// [`crate::snippet::encode_tags`] 同一个理由：用 sqlite3 打开库文件时那列还读得懂。
pub fn encode_tags(tags: &[SharedString]) -> String {
    if tags.is_empty() {
        return String::new();
    }
    serde_json::to_string(tags).unwrap_or_default()
}

/// 从 `notes.tags` 那一列读回标签。读不动就当没有。
pub fn decode_tags(raw: &str) -> Vec<SharedString> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    match serde_json::from_str(raw) {
        Ok(tags) => tags,
        Err(error) => {
            log::warn!("notes.tags 解析失败，这条笔记按没有标签处理：{error}");
            Vec::new()
        }
    }
}

#[cfg(test)]
#[path = "tests/note.rs"]
mod tests;
