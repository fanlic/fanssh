//! `ai_conversation_hosts` 表：一段助手对话绑定的主机列表（0..N 台）。
//!
//! 靠 `conversation_id` 指向 [`super::ai_conversation`]，删对话时由外键
//! `ON DELETE CASCADE` 连带删光；记下一份 `host_name` 快照，即便该主机尚未
//! 打开会话或被删改过，侧边会话栏依然能在标题正下方直观画出当时绑定的主机名。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "ai_conversation_hosts")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub conversation_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub host_id: String,
    #[sea_orm(default_value = "")]
    pub host_name: String,
    #[sea_orm(default_value = 0)]
    pub position: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
