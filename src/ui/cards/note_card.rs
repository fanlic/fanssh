//! 笔记列表里代表一条笔记的卡片。
//!
//! 自上而下三段，和片段卡片同构但更简单（笔记没有"发送"）：
//!
//! | 段 | 放什么 |
//! | --- | --- |
//! | 标题行 | 笔记标题，右边一个分类徽章 |
//! | 正文 | 凹槽里只画第一行，多行在末尾留省略号 |
//! | 注脚 | 标签，右边复制 / 编辑 / 删除 |
//!
//! 卡片自己什么也不做：复制、删除、编辑都以 [`NoteAction`] 报出去 ——
//! 它没有剪贴板，不知道在哪座窗口里，也不碰服务层。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Window, div, px,
};

use crate::{
    note::Note,
    ui::theme::{AppIcon, palette},
};
use rust_i18n::t;

/// 卡片四周的留白。
const PADDING: Pixels = px(10.);

/// 卡片里各段之间的缝。
const SECTION_GAP: Pixels = px(6.);

/// 注脚里最多摆几个标签，再多就挤掉右边那排按钮。
const MAX_TAGS: usize = 3;

/// 卡片上能点出来的那几件事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteAction {
    /// 把正文复制到剪贴板。
    Copy,
    Edit,
    Delete,
}

pub type NoteActionHandler = Rc<dyn Fn(&NoteAction, &mut Window, &mut App)>;

/// 笔记列表里的一条笔记。
#[derive(IntoElement)]
pub struct NoteCard {
    id: ElementId,
    note: Note,
    on_action: Option<NoteActionHandler>,
}

impl NoteCard {
    pub fn new(id: impl Into<ElementId>, note: Note) -> Self {
        Self {
            id: id.into(),
            note,
            on_action: None,
        }
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&NoteAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// 带上笔记自己的 id，不用列表序号：一屏上同时画着好几张卡片，
    /// 固定名字会让它们的按钮撞成同一个元素（debug 下 a11y 树重复 id 断言）。
    fn button_id(&self, suffix: &str) -> ElementId {
        ElementId::Name(SharedString::from(format!(
            "note-card-{suffix}:{}",
            self.note.id
        )))
    }

    fn emit(&self, button: Button, action: NoteAction) -> Button {
        let on_action = self.on_action.clone();
        button.on_click(move |_, window, cx| {
            if let Some(on_action) = on_action.as_ref() {
                on_action(&action, window, cx);
            }
        })
    }

    fn icon_button(&self, suffix: &str, icon: impl Into<Icon>) -> Button {
        Button::new(self.button_id(suffix))
            .ghost()
            .xsmall()
            .icon(icon)
    }

    fn render_header(&self, cx: &App) -> impl IntoElement {
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .child(self.note.title.clone()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px_1p5()
                    .rounded_sm()
                    .bg(palette::recessed(cx))
                    .border_1()
                    .border_color(cx.theme().sidebar_border)
                    .text_xs()
                    .text_color(palette::idle(cx))
                    .child(self.note.category.label()),
            )
    }

    /// 正文那个凹槽。只画第一行，多行在末尾留一个省略号
    /// （见 [`Note::preview`]）。
    fn render_body(&self, cx: &App) -> impl IntoElement {
        div()
            .w_full()
            .px_2()
            .py_1p5()
            .rounded(cx.theme().radius)
            .bg(palette::recessed(cx))
            .border_1()
            .border_color(cx.theme().sidebar_border)
            .truncate()
            .text_xs()
            .text_color(palette::idle(cx))
            .child(self.note.preview())
    }

    fn render_footer(&self, cx: &App) -> impl IntoElement {
        let chips: Vec<_> = self
            .note
            .tags
            .iter()
            .take(MAX_TAGS)
            .map(|tag| {
                div()
                    .flex_shrink_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_xs()
                    .text_color(palette::idle(cx))
                    .child(SharedString::from(format!("#{tag}")))
                    .into_any_element()
            })
            .collect();

        h_flex()
            .w_full()
            .gap_1()
            .items_center()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1p5()
                    .overflow_hidden()
                    .children(chips),
            )
            .child(
                self.emit(
                    self.icon_button("copy", IconName::Copy)
                        .tooltip(t!("notes_view.copy")),
                    NoteAction::Copy,
                ),
            )
            .child(
                self.emit(
                    self.icon_button(
                        "edit",
                        Icon::new(AppIcon::Pencil).text_color(palette::sky()),
                    )
                    .tooltip(t!("notes_view.edit")),
                    NoteAction::Edit,
                ),
            )
            .child(
                self.emit(
                    self.icon_button(
                        "delete",
                        Icon::new(AppIcon::Trash).text_color(cx.theme().danger),
                    )
                    .tooltip(t!("notes_view.delete")),
                    NoteAction::Delete,
                ),
            )
    }
}

impl RenderOnce for NoteCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        v_flex()
            .id(self.id.clone())
            .w_full()
            .p(PADDING)
            .gap(SECTION_GAP)
            .rounded(cx.theme().radius)
            .bg(palette::surface(cx))
            .border_1()
            .border_color(cx.theme().sidebar_border)
            .hover(|this| this.border_color(cx.theme().ring))
            .child(self.render_header(cx))
            .child(self.render_body(cx))
            .child(self.render_footer(cx))
    }
}
