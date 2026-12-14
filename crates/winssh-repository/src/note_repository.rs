//! `notes` 表的纯数据访问。

use sea_orm::{ActiveModelTrait, ConnectionTrait, DbErr, EntityTrait, QueryOrder};

use winssh_db::entities::note;

/// 笔记的数据操作。无状态，廉价克隆。
#[derive(Clone, Default)]
pub struct NoteRepository;

impl NoteRepository {
    /// 全部笔记，新建的在最前。
    ///
    /// 按 `created_at` 倒序而不是插入顺序：刚存进去那一条正是这一刻要用的。
    /// 同一秒里存进去两条时再拿 id 兜一道，保证顺序稳定。
    pub async fn load_all(&self, conn: &impl ConnectionTrait) -> Result<Vec<note::Model>, DbErr> {
        note::Entity::find()
            .order_by_desc(note::Column::CreatedAt)
            .order_by_desc(note::Column::Id)
            .all(conn)
            .await
    }

    /// 插入一条笔记，主键（id）必须已经填好。
    pub async fn insert(&self, conn: &impl ConnectionTrait, note: note::ActiveModel) -> Result<(), DbErr> {
        note::Entity::insert(note).exec(conn).await?;
        Ok(())
    }

    /// 按主键更新一条笔记；只有 `Set` 了的字段会被写。
    /// 笔记不存在时返回 [`DbErr::RecordNotFound`]。
    pub async fn update(&self, conn: &impl ConnectionTrait, note: note::ActiveModel) -> Result<(), DbErr> {
        note.update(conn).await?;
        Ok(())
    }

    /// 删除一条笔记，返回是否真的删掉了一行。
    pub async fn delete(&self, conn: &impl ConnectionTrait, id: &str) -> Result<bool, DbErr> {
        let result = note::Entity::delete_by_id(id).exec(conn).await?;
        Ok(result.rows_affected == 1)
    }
}
