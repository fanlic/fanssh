//! 笔记视图：侧边栏里存放随手记的那一块。
//!
//! 版式和命令片段视图同构，自上而下四段：标题行、搜索 + 分类片、列表、底部主操作。
//! 段与段之间用 1px 分隔线断开，中间那几段落在亮一档的内容表面上 ——
//! 换视图时侧边栏的骨架不跳。
//!
//! 和片段视图的差别：笔记不往会话里发东西，所以这里没有 Dock 的弱引用，
//! 卡片上只有复制（正文）、编辑、删除。笔记是全局的，不属于哪台主机，
//! 所以它进左侧 [`SidebarView`]，不进右栏的会话工具。
//!
//! 列表不做虚拟滚动：笔记是攒出来的几十条，卡片高度随正文与标签变化，
//! 量不出统一行高。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonCustomVariant, ButtonVariant, ButtonVariants as _},
    dialog::DialogButtonProps,
    h_flex,
    input::{Input, InputEvent, InputState},
    separator::Separator,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
};

use super::{GUTTER, ICON_SIZE, SidebarView, collapse_button, view_header};
use crate::{
    note::{Note, NoteCategory},
    service::NoteService,
    ui::{
        cards::{NoteAction, NoteCard},
        dialogs::{NoteFormDialog, NoteSavedHandler},
        theme::{AppIcon, palette},
    },
};
use rust_i18n::t;

/// 相邻分类片之间的缝，和片段视图同一个数。
const CHIP_GAP: gpui_kit::Pixels = gpui_kit::px(6.);

/// 列表里一张卡片下面留给下一张的缝。
const CARD_GAP: gpui_kit::Pixels = gpui_kit::px(8.);

/// 视图往外发的请求。增删改、复制它自己都办得了，
/// 剩下这一件归宿主：收起整个侧边栏。
#[derive(Clone, Debug)]
pub enum NotesViewEvent {
    Collapse,
}

pub struct NotesView {
    /// 笔记服务的入口。数据库是正本，界面持有快照；所有写操作都先经
    /// 服务层落库，再由 [`Self::reload`] 把快照换回来。
    service: NoteService,
    notes: Vec<Note>,
    /// 选中的分类。`None` 是"全部分类"。
    category: Option<NoteCategory>,
    search: Entity<InputState>,
    focus_handle: FocusHandle,
}

impl NotesView {
    pub fn new(service: NoteService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("notes_view.search_placeholder"))
        });
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();

        let mut this = Self {
            service,
            notes: Vec::new(),
            category: None,
            search,
            focus_handle: cx.focus_handle(),
        };
        this.reload(window, cx);
        this
    }

    /// 从服务层重读整份列表。所有写操作完成后都走这里。
    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let loaded = service.load_all().await;
            this.update_in(cx, |this, window, cx| match loaded {
                Ok(notes) => {
                    this.notes = notes;
                    cx.notify();
                }
                Err(error) => window.push_notification(
                    t!("notes_view.load_failed", error => format!("{error:#}")),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    /// 把"这条笔记存好了"接回自己身上。
    fn saved_handler(&self, cx: &mut Context<Self>) -> NoteSavedHandler {
        let view = cx.weak_entity();
        Rc::new(move |note, window, cx| {
            view.update(cx, |this, cx| this.note_saved(&note, window, cx))
                .ok();
        })
    }

    /// 存完一条之后的收尾：把筛子调到看得见它的位置，再重读列表。
    fn note_saved(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        if !self.category_admits(note) {
            self.category = None;
        }
        self.reload(window, cx);
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    fn category_admits(&self, note: &Note) -> bool {
        match self.category {
            None => true,
            Some(category) => note.category == category,
        }
    }

    /// 两道筛子都过了的那些：分类、搜索词。
    fn visible(&self, cx: &App) -> Vec<Note> {
        let query = self.query(cx);
        self.notes
            .iter()
            .filter(|note| self.category_admits(note) && note.matches(&query))
            .cloned()
            .collect()
    }

    /// 现在真的有笔记的那几个分类，按 [`NoteCategory::ALL`] 的顺序，每档带上条数。
    fn categories(&self) -> Vec<(NoteCategory, usize)> {
        NoteCategory::ALL
            .into_iter()
            .filter_map(|category| {
                let count = self
                    .notes
                    .iter()
                    .filter(|note| note.category == category)
                    .count();
                (count > 0).then_some((category, count))
            })
            .collect()
    }

    fn set_category(&mut self, category: Option<NoteCategory>, cx: &mut Context<Self>) {
        if self.category == category {
            return;
        }
        self.category = category;
        cx.notify();
    }

    fn run_action(
        &mut self,
        action: NoteAction,
        note: &Note,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            NoteAction::Copy => self.copy(note, window, cx),
            NoteAction::Edit => self.edit(note, window, cx),
            NoteAction::Delete => self.confirm_delete(note, window, cx),
        }
    }

    /// 复制正文到剪贴板。复制的是存下来的那一份，原样。
    fn copy(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        if note.body.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(note.body.to_string()));
        window.push_notification(t!("notes_view.copied", name => note.title), cx);
    }

    /// 新建一条笔记。
    pub fn new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_saved = self.saved_handler(cx);
        NoteFormDialog::open(self.service.clone(), on_saved, None, window, cx);
    }

    fn edit(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        let on_saved = self.saved_handler(cx);
        NoteFormDialog::open(
            self.service.clone(),
            on_saved,
            Some(note.clone()),
            window,
            cx,
        );
    }

    /// 删除确认。删掉的是一条随手记，不可恢复，所以问一句。
    /// 删除前问一句。会丢东西的动作配危险色的按钮。
    fn confirm_delete(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.clone();
        let view = cx.weak_entity();
        let id = note.id.to_string();
        let title = note.title.to_string();

        window.open_alert_dialog(cx, move |alert, _, _| {
            // 外壳闭包是 `Fn`，弹一次搭一次：捕获的工作对象在这里各自复制一份，
            // 才能挪进"删除"那个会消费它们的回调里。
            let service = service.clone();
            let view = view.clone();
            let id = id.clone();
            alert
                .title(t!("notes_view.delete_title"))
                .description(SharedString::from(t!(
                    "notes_view.delete_confirm",
                    name => title,
                )))
                .confirm()
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(t!("notes_view.delete"))
                        .ok_variant(ButtonVariant::Danger)
                        .cancel_text(t!("notes_view.cancel"))
                        .show_cancel(true),
                )
                .on_ok(move |_, window, cx| {
                    let service = service.clone();
                    let view = view.clone();
                    let id = id.clone();
                    window
                        .spawn(cx, async move |cx| {
                            let result = service.delete(&id).await;
                            view.update_in(cx, |view, window, cx| match result {
                                Ok(()) => view.reload(window, cx),
                                Err(error) => window.push_notification(
                                    t!("notes_view.delete_failed", error => format!("{error:#}")),
                                    cx,
                                ),
                            })
                            .ok();
                        })
                        .detach();
                    // 返回真：确认框收起，无论删没删成 —— 删不成已经有通知了。
                    true
                })
        });
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        view_header(SidebarView::Notes, cx)
            .child(
                Button::new("notes-view-add")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(t!("notes_view.new_note"))
                    .accessibility_id(t!("notes_view.new_note"))
                    .on_click(cx.listener(|this, _, window, cx| this.new_note(window, cx))),
            )
            .child(
                collapse_button()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(NotesViewEvent::Collapse))),
            )
    }

    fn render_filters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut chips = vec![self.render_category_chip(
            0,
            None,
            SharedString::from(t!("notes_view.filter_all", count => self.notes.len())),
            cx,
        )];
        for (ix, (category, count)) in self.categories().into_iter().enumerate() {
            chips.push(self.render_category_chip(
                ix + 1,
                Some(category),
                SharedString::from(format!("{} ({count})", category.label())),
                cx,
            ));
        }

        v_flex()
            .flex_shrink_0()
            .px(GUTTER)
            .py(GUTTER)
            .gap(GUTTER)
            .child(
                Input::new(&self.search)
                    .cleanable(true)
                    .prefix(
                        Icon::new(IconName::Search)
                            .with_size(ICON_SIZE)
                            .text_color(palette::idle(cx)),
                    )
                    .w_full()
                    .bg(palette::surface(cx)),
            )
            .child(
                h_flex()
                    .id("notes-view-categories")
                    .w_full()
                    .gap(CHIP_GAP)
                    .overflow_x_scroll()
                    .children(chips),
            )
    }

    fn render_category_chip(
        &self,
        ix: usize,
        category: Option<NoteCategory>,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> Button {
        let selected = self.category == category;
        let variant = ButtonCustomVariant::new(cx)
            .color(palette::surface(cx))
            .foreground(match selected {
                true => cx.theme().sidebar_foreground,
                false => palette::idle(cx),
            })
            .hover(palette::surface_strong(cx))
            .active(palette::surface_strong(cx));

        Button::new(("notes-view-category", ix))
            .custom(variant)
            .small()
            .rounded(cx.theme().radius)
            .label(label)
            .when(selected, |this| {
                this.border_1().border_color(palette::blue())
            })
            .on_click(cx.listener(move |this, _, _, cx| this.set_category(category, cx)))
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible(cx);
        let empty = self.notes.is_empty();

        div()
            .flex_1()
            .min_h_0()
            .bg(palette::surface(cx))
            .map(|this| match visible.is_empty() {
                true => this.child(self.render_empty(empty, cx)),
                false => this.child(
                    v_flex()
                        .id("notes-view-list")
                        .size_full()
                        .px(GUTTER)
                        .py_1()
                        .gap(CARD_GAP)
                        .overflow_y_scroll()
                        .children(
                            visible
                                .into_iter()
                                .enumerate()
                                .map(|(ix, note)| self.render_card(ix, note, cx)),
                        ),
                ),
            })
    }

    fn render_card(&self, ix: usize, note: Note, cx: &mut Context<Self>) -> NoteCard {
        let actioned = note.clone();
        NoteCard::new(("note", ix), note).on_action(cx.listener(
            move |this, action: &NoteAction, window, cx| {
                this.run_action(*action, &actioned, window, cx);
            },
        ))
    }

    fn render_empty(&self, no_notes: bool, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .p_6()
            .gap_2()
            .items_center()
            .justify_center()
            .text_center()
            .child(
                Icon::new(AppIcon::Note)
                    .large()
                    .text_color(palette::idle(cx)),
            )
            .child(div().text_sm().child(SharedString::from(match no_notes {
                true => t!("notes_view.empty"),
                false => t!("notes_view.no_match"),
            })))
            .when(no_notes, |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(palette::idle(cx))
                        .child(SharedString::from(t!("notes_view.empty_hint"))),
                )
            })
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let blue = palette::blue();
        let variant = ButtonCustomVariant::new(cx)
            .color(blue)
            .foreground(palette::on_accent())
            .hover(blue.lighten(0.08))
            .active(blue.darken(0.08));

        div()
            .flex_shrink_0()
            .p(GUTTER)
            .border_t_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                Button::new("notes-view-new")
                    .custom(variant)
                    .bg(blue)
                    .rounded(cx.theme().radius)
                    .icon(IconName::Plus)
                    .label(t!("notes_view.new_note"))
                    .w_full()
                    .on_click(cx.listener(|this, _, window, cx| this.new_note(window, cx))),
            )
    }
}

impl EventEmitter<NotesViewEvent> for NotesView {}

impl Focusable for NotesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for NotesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .child(self.render_header(cx))
            .child(self.render_filters(cx))
            .child(Separator::horizontal().color(cx.theme().sidebar_border))
            .child(self.render_list(cx))
            .child(Separator::horizontal().color(cx.theme().sidebar_border))
            .child(self.render_footer(cx))
    }
}
