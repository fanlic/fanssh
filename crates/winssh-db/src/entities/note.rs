//! `notes` 表：一条笔记。
//!
//! 和 `hosts`、`snippets` 之间都没有关系：笔记记的是"这件事我记着"，
//! 不属于哪台机器，也不发到哪条会话（领域模型见 `winssh-domain` 的 `note` 模块）。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "notes")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub title: String,
    /// 分类：`general` / `server` / `command` / `troubleshooting`，
    /// 认不出的按缺省档读回。
    #[sea_orm(default_value = "general")]
    pub category: String,
    /// 正文，可以多行。
    #[sea_orm(default_value = "")]
    pub body: String,
    /// 标签，JSON 编码的一串字符串。空串表示一个都没有。
    #[sea_orm(default_value = "")]
    pub tags: String,
    /// 建档时间，`YYYY-MM-DD HH:MM:SS`。列表按它倒序排，新建的在最前 ——
    /// 存成这个格式而不是时间戳，是因为它按字典序排就是按时间排，
    /// 而用 sqlite3 打开库文件时也还读得懂。
    #[sea_orm(default_value = "")]
    pub created_at: String,
    #[sea_orm(default_value = "")]
    pub updated_at: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
