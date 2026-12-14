//! 笔记（note）数据模型已下沉到 `winssh-domain`（见 [`winssh_domain::note`]）：
//! `Note`/`NoteCategory`/`NoteDraft` 与标签编解码都在那里。这里只做再导出，
//! 保持 `crate::note::*` 路径不变 —— 落库归 [`crate::service::NoteService`]。

pub use winssh_domain::note::*;
