//! 新建 / 编辑笔记的对话框。
//!
//! 自上而下：标题、分类、标签、正文。笔记没有片段的参数那一套，也不往
//! 会话里发东西 —— 它只在本机读写，所以这张表比 [`super::SnippetFormDialog`]
//! 短得多。删除不在这张表上：卡片上那个垃圾桶才是入口，一处入口比两处清楚。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, Icon, IndexPath, Sizable as _, StyledExt as _, WindowExt as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    select::{Select, SelectState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};

use crate::{
    note::{Note, NoteCategory, NoteDraft},
    service::NoteService,
    ui::theme::{AppIcon, palette},
};
use rust_i18n::t;

/// 一条笔记存好之后的收尾：交回宿主，由宿主重读列表并调整筛选。
pub type NoteSavedHandler = Rc<dyn Fn(Note, &mut Window, &mut App)>;

/// 正文那一格的高度。五行 —— 够写清一段操作记录或几行配置，
/// 又不至于把底部按钮挤出对话框。
const BODY_BOX_HEIGHT: gpui_kit::Pixels = px(140.);

fn category_labels() -> Vec<SharedString> {
    NoteCategory::ALL.map(|category| category.label()).to_vec()
}

fn field(label: SharedString, input: impl IntoElement, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .w_full()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(input)
}

fn render_header(title: SharedString, cx: &App) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(cx.theme().radius)
                .bg(palette::teal().opacity(0.1))
                .border_1()
                .border_color(palette::teal().opacity(0.3))
                .text_color(palette::teal())
                .child(Icon::new(AppIcon::Note).with_size(px(16.))),
        )
        .child(
            v_flex()
                .gap(px(2.))
                .child(div().text_sm().font_semibold().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(SharedString::from(t!("note_form.subtitle"))),
                ),
        )
}

pub struct NoteFormDialog {
    title: Entity<InputState>,
    category: Entity<SelectState<Vec<SharedString>>>,
    body: Entity<TextareaState>,
    tag_input: Entity<InputState>,
    tags: Vec<SharedString>,
}

impl NoteFormDialog {
    /// 弹出对话框。`editing` 给出正在编辑的笔记就进入编辑模式。
    pub fn open(
        service: NoteService,
        on_saved: NoteSavedHandler,
        editing: Option<Note>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let form = cx.new(|cx| Self::new(editing.as_ref(), window, cx));

        window.open_dialog(cx, move |dialog, window, cx| {
            let editing = editing.clone();
            let is_editing = editing.is_some();
            let blue = palette::blue();
            let submit_variant = ButtonCustomVariant::new(cx)
                .color(blue)
                .foreground(palette::on_accent())
                .hover(blue.lighten(0.08))
                .active(blue.darken(0.08));

            let submit_form = form.clone();
            let submit_service = service.clone();
            let submit_saved = on_saved.clone();

            dialog
                .w(px(560.))
                .max_h(super::max_form_height(window))
                .title(render_header(
                    match is_editing {
                        true => t!("note_form.title_edit").into(),
                        false => t!("note_form.title_new").into(),
                    },
                    cx,
                ))
                .child(form.clone())
                .footer(
                    div()
                        .w_full()
                        .pt_3()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .w_full()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("note-form-cancel")
                                        .ghost()
                                        .label(t!("note_form.cancel"))
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                )
                                .child(
                                    Button::new("note-form-submit")
                                        .custom(submit_variant)
                                        .bg(blue)
                                        .rounded(cx.theme().radius)
                                        .label(match is_editing {
                                            true => t!("note_form.save"),
                                            false => t!("note_form.create"),
                                        })
                                        .on_click(move |_, window, cx| {
                                            let outcome = submit_form
                                                .update(cx, |state, cx| state.build_draft(cx));
                                            let draft = match outcome {
                                                Ok(draft) => draft,
                                                Err(message) => {
                                                    window.push_notification(message, cx);
                                                    return;
                                                }
                                            };

                                            let service = submit_service.clone();
                                            let on_saved = submit_saved.clone();
                                            let editing = editing.clone();
                                            window
                                                .spawn(cx, async move |cx| {
                                                    let outcome = match &editing {
                                                        None => service.insert(draft).await,
                                                        Some(note) => {
                                                            service.update(&note.id, draft).await
                                                        }
                                                    };

                                                    let saved = outcome.is_ok();
                                                    cx.update(|window, cx| match outcome {
                                                        Ok(note) => on_saved(note, window, cx),
                                                        Err(error) => window.push_notification(
                                                            t!(
                                                                "note_form.save_failed",
                                                                error => format!("{error:#}"),
                                                            ),
                                                            cx,
                                                        ),
                                                    })
                                                    .ok();
                                                    if saved {
                                                        cx.update(|window, cx| {
                                                            window.close_dialog(cx)
                                                        })
                                                        .ok();
                                                    }
                                                })
                                                .detach();
                                        }),
                                ),
                        ),
                )
        });
    }

    fn new(editing: Option<&Note>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text =
            |pick: fn(&Note) -> String| -> String { editing.map(pick).unwrap_or_default() };

        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("note_form.title_placeholder"))
                .default_value(text(|note| note.title.to_string()))
        });
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(t!("note_form.body_placeholder"))
                .default_value(text(|note| note.body.to_string()))
        });
        let tag_input = cx
            .new(|cx| InputState::new(window, cx).placeholder(t!("note_form.tag_placeholder")));

        let category_ix = editing.map(|note| note.category.index()).unwrap_or_default();
        let category = cx.new(|cx| {
            SelectState::new(category_labels(), Some(IndexPath::new(category_ix)), window, cx)
        });

        cx.subscribe_in(
            &tag_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_tag(window, cx);
                }
            },
        )
        .detach();

        Self {
            title,
            category,
            body,
            tag_input,
            tags: editing.map(|note| note.tags.clone()).unwrap_or_default(),
        }
    }

    /// 回车把输入里的标签收进列表，去重、去空白。
    fn add_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.tag_input.read(cx).value().trim().to_string();
        if raw.is_empty() {
            return;
        }
        let tag = SharedString::from(raw);
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
        self.tag_input.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 校验必填项并组装一份待入库的 [`NoteDraft`]。
    fn build_draft(&self, cx: &App) -> Result<NoteDraft, SharedString> {
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            return Err(t!("note_form.required_title").into());
        }
        let category = NoteCategory::from_index(
            self.category
                .read(cx)
                .selected_index(cx)
                .map(|index| index.row)
                .unwrap_or_default(),
        );
        Ok(NoteDraft {
            title,
            category,
            body: self.body.read(cx).value().to_string(),
            tags: self.tags.iter().map(|tag| tag.to_string()).collect(),
        })
    }

    /// 标签那一格：输入框 + 已经收进来的标签片。
    fn render_tags_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chips: Vec<_> = self
            .tags
            .iter()
            .map(|tag| {
                div()
                    .flex_shrink_0()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .bg(palette::recessed(cx))
                    .border_1()
                    .border_color(cx.theme().sidebar_border)
                    .text_xs()
                    .text_color(palette::idle(cx))
                    .child(SharedString::from(format!("#{tag}")))
                    .into_any_element()
            })
            .collect();

        v_flex()
            .w_full()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(cx.theme().muted_foreground)
                    .child(SharedString::from(t!("note_form.field_tags"))),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_1()
                    .child(Input::new(&self.tag_input).w_full())
                    .children(chips),
            )
    }
}

impl Render for NoteFormDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .pb_1()
            .child(field(
                t!("note_form.field_title").into(),
                Input::new(&self.title).w_full(),
                cx,
            ))
            .child(field(
                t!("note_form.field_category").into(),
                Select::new(&self.category).w_full(),
                cx,
            ))
            .child(self.render_tags_row(cx))
            .child(field(
                t!("note_form.field_body").into(),
                v_flex()
                    .w_full()
                    .h(BODY_BOX_HEIGHT)
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        Textarea::new(&self.body).h_full(),
                    ),
                cx,
            ))
    }
}
