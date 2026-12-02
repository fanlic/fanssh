//! `ai_conversations` 表：智能助手的一段对话。
//!
//! 消息在 [`super::ai_message`]，靠 `conversation_id` 挂过来；删对话
//! 连带删消息（外键 `ON DELETE CASCADE`）。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "ai_conversations")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// 标题，取自第一条提问的开头。
    pub title: String,
    /// 历史单机绑定列（已迁移至 `ai_conversation_hosts`，保留列兼容老库结构）。
    #[sea_orm(default_value = "")]
    pub host_id: String,
    /// 是否置顶在侧边会话栏顶部（0 = 否，1 = 是）。
    #[sea_orm(default_value = 0)]
    pub pinned: i32,
    /// 这段对话用的模型（助手配置里的模型 id）。空串是没挑过。
    #[sea_orm(default_value = "")]
    pub model_id: String,
    /// 这段对话用的思考强度（`none` / `low` / … / `max`）。空串是没挑过。
    #[sea_orm(default_value = "")]
    pub thinking_effort: String,
    /// `YYYY-MM-DD HH:MM:SS`，格式的理由见 [`super::snippet::Model::created_at`]。
    #[sea_orm(default_value = "")]
    pub created_at: String,
    /// 最近一条消息落下的时间，对话列表按它倒序排。
    #[sea_orm(default_value = "")]
    pub updated_at: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
