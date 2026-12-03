//! 欢迎面板：中心区还没有会话时的那一页。
//!
//! 设计稿（`design/sketches/welcome_redesign.html`）把这一页叫 **ONE LINE**：
//! 左边是标题、分组图例与一句诚实的说明，右边是从提示符光口出发的光纤。
//! 每根光纤的颜色来自主机所属分组，落点来自主机的协议 —— SSH 落在端口排
//! 第一行，S3 落在第四行，VNC 落在第六行。这里没有"最近连接"，也没有
//! 延迟读数；画出来的每一个数都能在库里找到。
//!
//! 这一层不自己扫描全部主机：主机视图加载完会发
//! [`HostExplorerEvent::HostsChanged`]，外壳把分组快照递进来，这里只留一份
//! 预先算好的小快照（最多六根光纤、三行图例）。
//!
//! 宽窗走设计稿的绝对版式；窄窗退成一条竖向流，图例压成一行。两种版式
//! 共用同一组事件，宿主（[`crate::ui::Workspace`]）决定每个动作怎么落地。

use std::ops::Range;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    dock::{BasePanel, Panel, PanelEvent},
    h_flex,
    kbd::Kbd,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledText, Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px,
    relative, rgb,
};
use rust_i18n::t;

use crate::{
    host::{Host, HostGroup, HostKind},
    ui::{
        elements::{
            FiberSpec, LoomColors, PROMPT_HEIGHT, PROMPT_TOP, RAIL_FOOTER, RAIL_HEADER,
            RAIL_HEIGHT, RAIL_RIGHT, RAIL_ROW, RAIL_TOP, RAIL_WIDTH, WelcomeLoomElement,
            endpoint_y, label_slot,
        },
        theme::{AppIcon, palette},
    },
};

/// 左栏距窗口左缘的距离。标题、图例、提示符共用同一条竖线。
const CONTENT_LEFT: Pixels = px(48.);
/// 左栏上沿。
const HEAD_TOP: Pixels = px(44.);
/// 设计稿里提示符右缘在画布的 41.8% 处，也是光纤的起点。
/// 用 `right()` 的百分比让提示符右缘始终落在这条线上。
const ORIGIN_RIGHT: f32 = 1. - crate::ui::elements::ORIGIN_X;

/// 设计稿里图例的上沿。图例与说明是一个整体，跟着这条线往下流。
const LEGEND_TOP: f32 = 356. / 822.;
/// 设计稿里提示符下方那行操作提示的位置。
const HINT_TOP: f32 = 658. / 822.;
/// 底部薄栏高度。
const FOOTER_HEIGHT: Pixels = px(32.);

/// 宽版只在窗口容得下完整画布时才出现。窄一档就退成竖向流，
/// 不把光纤与标签挤成一团。
const FULL_MIN_WIDTH: Pixels = px(1280.);
const FULL_MIN_HEIGHT: Pixels = px(720.);

pub struct WelcomePanel {
    focus_handle: FocusHandle,
    data: WelcomeData,
}

/// 欢迎页上的动作。面板不知道宿主怎么开主机、怎么开面板，
/// 只把"要做什么"发出去。
#[derive(Clone, Debug)]
pub enum WelcomeEvent {
    /// 关闭欢迎页。
    Close,
    /// 打开这台主机的会话。
    OpenHost(Host),
    /// 打开命令面板。
    OpenCommandPalette,
    /// 新建一台主机。
    NewHost,
    /// 开一条本地 Shell。
    OpenLocalShell,
    /// 新建一个会话组。
    NewSessionGroup,
    /// 侧边栏切回主机列表。
    ShowHosts,
}

impl WelcomePanel {
    pub fn new(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            focus_handle: cx.focus_handle(),
            data: WelcomeData::default(),
        })
    }

    /// 主机视图加载或刷新之后递进来的一份分组快照。
    pub fn set_groups(&mut self, groups: Vec<HostGroup>, cx: &mut Context<Self>) {
        self.data = WelcomeData::build(&groups);
        cx.notify();
    }

    fn is_empty(&self) -> bool {
        self.data.total_hosts == 0
    }

    fn title_size(window: &Window) -> Pixels {
        // 侧边栏默认 300、两根活动栏各 48，先按这个口径估中心区宽度。
        // 右栏展开时会再窄一截，文字仍能换行，不至于溢出。
        let viewport = window.viewport_size().width.as_f32();
        let center = (viewport - 48. * 2. - 300.).max(700.);
        let head = center * (1. - ORIGIN_RIGHT) - CONTENT_LEFT.as_f32();
        px((head / 430. * 56.).clamp(38., 56.))
    }

    fn head(&self, title_size: Pixels, colors: &WelcomeColors, cx: &Context<Self>) -> AnyElement {
        v_flex()
            .absolute()
            .left(CONTENT_LEFT)
            .right(relative(ORIGIN_RIGHT))
            .top(HEAD_TOP)
            .child(self.eyebrow(colors))
            .child(self.title_block(title_size, colors).mt(px(18.)))
            .child(self.subtitle(colors).mt(px(17.)))
            .child(self.actions(colors, cx).mt(px(19.)))
            .into_any_element()
    }

    fn eyebrow(&self, colors: &WelcomeColors) -> AnyElement {
        let label = if self.is_empty() {
            t!("welcome.eyebrow_empty")
        } else {
            t!("welcome.eyebrow_ready")
        };

        h_flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .size(px(11.))
                    .rounded_full()
                    .bg(colors.accent.opacity(0.16))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(5.)).rounded_full().bg(colors.accent)),
            )
            .child(
                div()
                    .font_family(colors.mono.clone())
                    .text_size(px(9.))
                    .text_color(colors.accent)
                    .child(SharedString::from(label)),
            )
            .child(
                div()
                    .ml_auto()
                    .font_family(colors.mono.clone())
                    .text_size(px(9.))
                    .text_color(colors.faint)
                    .child(SharedString::from(format!(
                        "v{}",
                        env!("CARGO_PKG_VERSION")
                    ))),
            )
            .into_any_element()
    }

    fn title_block(&self, size: Pixels, colors: &WelcomeColors) -> gpui_kit::Div {
        let (lead, line2, accent_start, accent_end) = if self.is_empty() {
            let lead = t!("welcome.hero_empty_lead").to_string();
            let accent = t!("welcome.hero_empty_accent").to_string();
            (lead, accent.clone(), 0, accent.len())
        } else {
            let join = t!("welcome.hero_join").to_string();
            let accent = t!("welcome.hero_accent").to_string();
            let tail = t!("welcome.hero_tail").to_string();
            let line2 = format!("{join}{accent}{tail}");
            let start = join.len();
            let end = start + accent.len();
            (t!("welcome.hero_lead").to_string(), line2, start, end)
        };

        v_flex()
            .text_size(size)
            .font_weight(FontWeight::BOLD)
            .line_height(relative(1.08))
            .text_color(colors.fg)
            .child(div().child(SharedString::from(lead)))
            .child(div().child(
                StyledText::new(SharedString::from(line2)).with_highlights([(
                    accent_start..accent_end,
                    HighlightStyle {
                        color: Some(colors.accent),
                        ..Default::default()
                    },
                )]),
            ))
    }

    fn subtitle(&self, colors: &WelcomeColors) -> gpui_kit::Div {
        let (line1, line2) = if self.is_empty() {
            (
                t!("welcome.sub_empty").to_string(),
                t!("welcome.sub_empty_hint").to_string(),
            )
        } else {
            (
                t!(
                    "welcome.sub_ready",
                    hosts => self.data.total_hosts,
                    groups => self.data.total_groups,
                    kinds => self.data.present_kinds()
                )
                .to_string(),
                t!("welcome.sub_ready_hint").to_string(),
            )
        };
        let highlights = digit_highlights(&line1, colors.soft);

        v_flex()
            .max_w(px(390.))
            .text_size(px(12.5))
            .line_height(relative(1.8))
            .text_color(colors.muted)
            .child(
                div().child(StyledText::new(SharedString::from(line1)).with_highlights(highlights)),
            )
            .child(
                div()
                    .text_color(colors.faint)
                    .child(SharedString::from(line2)),
            )
    }

    fn actions(&self, colors: &WelcomeColors, cx: &Context<Self>) -> gpui_kit::Div {
        h_flex()
            .flex_wrap()
            .gap(px(7.))
            .child(action_button(
                "welcome-new-host",
                IconName::Plus,
                SharedString::from(t!("welcome.action_new_host")),
                true,
                colors,
                cx.listener(|_, _, _, cx| cx.emit(WelcomeEvent::NewHost)),
            ))
            .child(action_button(
                "welcome-local-shell",
                AppIcon::Terminal,
                SharedString::from(t!("welcome.action_local_shell")),
                false,
                colors,
                cx.listener(|_, _, _, cx| cx.emit(WelcomeEvent::OpenLocalShell)),
            ))
            .child(action_button(
                "welcome-session-group",
                AppIcon::Layers,
                SharedString::from(t!("welcome.action_session_group")),
                false,
                colors,
                cx.listener(|_, _, _, cx| cx.emit(WelcomeEvent::NewSessionGroup)),
            ))
    }

    fn prompt(&self, colors: &WelcomeColors, with_port: bool, cx: &Context<Self>) -> AnyElement {
        let keystroke = {
            #[cfg(target_os = "macos")]
            let keys = "cmd-k";
            #[cfg(not(target_os = "macos"))]
            let keys = "ctrl-k";
            Keystroke::parse(keys).ok()
        };

        h_flex()
            .id("welcome-prompt")
            .relative()
            .w_full()
            .h(PROMPT_HEIGHT)
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.bg.opacity(0.72))
            .shadow_lg()
            .text_color(colors.faint)
            .cursor_pointer()
            .hover({
                let border = colors.accent.opacity(0.5);
                let background = colors.bg.opacity(0.9);
                move |this| this.border_color(border).bg(background)
            })
            .child(
                div()
                    .font_family(colors.mono.clone())
                    .text_size(px(19.))
                    .text_color(colors.accent)
                    .child("❯"),
            )
            .child(
                div()
                    .w(px(2.))
                    .h(px(18.))
                    .rounded(px(1.))
                    .bg(colors.accent.opacity(0.85)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(colors.faint)
                    .child(SharedString::from(t!("welcome.search_placeholder"))),
            )
            .children(keystroke.map(|stroke| {
                Kbd::new(stroke)
                    .outline()
                    .text_size(px(9.))
                    .px(px(5.))
                    .py(px(2.))
                    .text_color(colors.faint)
            }))
            .when(with_port, |this| {
                this.child(
                    div()
                        .absolute()
                        .right(px(-9.))
                        .top(px(15.))
                        .size(px(18.))
                        .rounded_full()
                        .bg(colors.accent.opacity(0.16))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().size(px(8.)).rounded_full().bg(colors.origin)),
                )
            })
            .on_click(cx.listener(|_, _, _, cx| cx.emit(WelcomeEvent::OpenCommandPalette)))
            .into_any_element()
    }

    fn hint(&self, colors: &WelcomeColors) -> AnyElement {
        h_flex()
            .items_center()
            .gap(px(8.))
            .font_family(colors.mono.clone())
            .text_size(px(8.5))
            .text_color(colors.faint)
            .child(SharedString::from(t!("welcome.hint_filter")))
            .child(div().opacity(0.45).child("·"))
            .child(key_hint("↑↓", colors))
            .child(SharedString::from(t!("welcome.hint_select")))
            .child(key_hint("↵", colors))
            .child(SharedString::from(t!("welcome.hint_connect")))
            .into_any_element()
    }

    fn legend(&self, colors: &WelcomeColors) -> AnyElement {
        let mut block = v_flex()
            .absolute()
            .left(CONTENT_LEFT)
            .right(relative(ORIGIN_RIGHT))
            .top(relative(LEGEND_TOP));

        if self.is_empty() {
            return block
                .child(
                    div()
                        .max_w(px(330.))
                        .text_size(px(11.))
                        .line_height(relative(1.75))
                        .text_color(colors.faint)
                        .child(SharedString::from(t!("welcome.note_empty"))),
                )
                .into_any_element();
        }

        block = block.child(
            h_flex()
                .h(px(20.))
                .items_center()
                .gap(px(9.))
                .border_b_1()
                .border_color(colors.line_soft)
                .child(
                    div()
                        .font_family(colors.mono.clone())
                        .text_size(px(8.5))
                        .text_color(colors.accent)
                        .child(SharedString::from(t!("welcome.bundles"))),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(colors.muted)
                        .child(SharedString::from(t!("welcome.bundles_hint"))),
                )
                .child(
                    div()
                        .ml_auto()
                        .font_family(colors.mono.clone())
                        .text_size(px(8.5))
                        .text_color(colors.faint)
                        .child(SharedString::from(t!(
                            "welcome.hosts_count",
                            n => self.data.total_hosts
                        ))),
                ),
        );

        block = block.children(self.data.groups.iter().map(|group| {
            let mix = group
                .mix
                .iter()
                .map(|(kind, count)| format!("{} {}", kind.label(), count))
                .collect::<Vec<_>>()
                .join(" · ");
            let mix = if group.more_kinds > 0 {
                format!("{mix}  +{}", group.more_kinds)
            } else {
                mix
            };
            let count = if group.count == 1 {
                t!("welcome.group_count_one").to_string()
            } else {
                t!("welcome.group_count", n => group.count).to_string()
            };

            h_flex()
                .h(px(40.))
                .items_center()
                .gap(px(9.))
                .border_b_1()
                .border_color(colors.line_soft)
                .child(
                    div().w(px(12.)).flex().items_center().child(
                        div()
                            .size(px(6.))
                            .rounded_full()
                            .bg(colors.tone(group.tone)),
                    ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(3.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(colors.soft)
                                .child(group.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .font_family(colors.mono.clone())
                                .text_size(px(8.))
                                .text_color(colors.faint)
                                .child(SharedString::from(mix)),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(colors.mono.clone())
                        .text_size(px(9.))
                        .text_color(colors.muted)
                        .child(SharedString::from(count)),
                )
        }));

        let lead = t!("welcome.note_lead").to_string();
        let emphasis = t!("welcome.note_emphasis").to_string();
        let note = format!("{lead}{emphasis}");
        block
            .child(
                div()
                    .mt(px(10.))
                    .max_w(px(330.))
                    .text_size(px(11.))
                    .line_height(relative(1.75))
                    .text_color(colors.faint)
                    .child(StyledText::new(SharedString::from(note)).with_highlights([(
                        lead.len()..lead.len() + emphasis.len(),
                        HighlightStyle {
                            color: Some(colors.muted),
                            font_weight: Some(FontWeight::MEDIUM),
                            ..Default::default()
                        },
                    )])),
            )
            .into_any_element()
    }

    fn labels(&self, colors: &WelcomeColors, cx: &Context<Self>) -> Vec<AnyElement> {
        let count = self.data.strands.len();
        self.data
            .strands
            .iter()
            .enumerate()
            .map(|(index, strand)| {
                let (left, top) = label_slot(index, count);
                let host = strand.host.clone();
                let name = strand.host.name.clone();
                let kind = strand.host.kind.label();
                let tone = colors.tone(strand.tone);

                div()
                    .id(SharedString::from(format!("welcome-host-{index}")))
                    .absolute()
                    .left(relative(left))
                    .top(relative(top))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .h(px(18.))
                    .px(px(7.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.chip)
                    .shadow_sm()
                    .cursor_pointer()
                    .text_size(px(9.5))
                    .text_color(colors.soft)
                    .hover(move |this| this.border_color(tone.opacity(0.55)))
                    .child(div().size(px(5.)).rounded_full().bg(tone))
                    .child(div().max_w(px(110.)).truncate().child(name))
                    .child(
                        div()
                            .font_family(colors.mono.clone())
                            .text_size(px(7.5))
                            .text_color(colors.faint)
                            .child(SharedString::from(kind)),
                    )
                    .on_click(
                        cx.listener(move |_, _, _, cx| {
                            cx.emit(WelcomeEvent::OpenHost(host.clone()))
                        }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn rail(&self, colors: &WelcomeColors) -> AnyElement {
        let present = self.data.present_kinds();
        let row_height = relative(RAIL_ROW / RAIL_HEIGHT);

        v_flex()
            .absolute()
            .right(relative(RAIL_RIGHT))
            .top(relative(RAIL_TOP))
            .w(relative(RAIL_WIDTH))
            .h(relative(RAIL_HEIGHT))
            // 插口是骑在端口排左沿上的半圆光点（设计稿里 left:-4），不能裁掉。
            .rounded(px(6.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.bg.opacity(0.72))
            .shadow_lg()
            .child(
                h_flex()
                    .h(relative(RAIL_HEADER / RAIL_HEIGHT))
                    .px(px(10.))
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(colors.line)
                    .font_family(colors.mono.clone())
                    .text_size(px(8.5))
                    .text_color(colors.muted)
                    .child(SharedString::from(t!("welcome.ports")))
                    .child(
                        div()
                            .text_color(colors.accent)
                            .child(SharedString::from(format!("{present} / 10"))),
                    ),
            )
            .children(HostKind::ALL.iter().enumerate().map(|(index, kind)| {
                let count = self.data.kind_counts[index];
                let on = count > 0;
                let last = index + 1 == HostKind::ALL.len();

                h_flex()
                    .relative()
                    .h(row_height)
                    .items_center()
                    .gap(px(7.))
                    .pl(px(15.))
                    .pr(px(9.))
                    .when(!last, |this| {
                        this.border_b_1().border_color(colors.line_soft)
                    })
                    .when(on, |this| this.bg(colors.fg.opacity(0.032)))
                    .child(
                        div()
                            .absolute()
                            .left(px(-8.))
                            .top(relative(0.5))
                            .mt(px(-8.))
                            .size(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(on, |this| this.bg(colors.accent.opacity(0.16)))
                            .rounded_full()
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(if on { colors.origin } else { colors.faint })
                                    .bg(if on { colors.origin } else { colors.bg }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(colors.mono.clone())
                            .text_size(px(8.5))
                            .text_color(if on { colors.soft } else { colors.faint })
                            .child(kind.label()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_family(colors.mono.clone())
                            .text_size(px(8.))
                            .text_color(if on { colors.soft } else { colors.faint })
                            .child(SharedString::from(if on {
                                count.to_string()
                            } else {
                                "—".to_string()
                            })),
                    )
                    .when(on, |this| {
                        this.child(
                            div()
                                .absolute()
                                .left(px(15.))
                                .right(px(9.))
                                .bottom(px(10.))
                                .h(px(1.))
                                .bg(linear_gradient(
                                    90.,
                                    linear_color_stop(colors.fg.opacity(0.08), 0.),
                                    linear_color_stop(colors.fg.opacity(0.), 1.),
                                )),
                        )
                    })
            }))
            .child(
                h_flex()
                    .h(relative(RAIL_FOOTER / RAIL_HEIGHT))
                    .px(px(10.))
                    .items_center()
                    .border_t_1()
                    .border_color(colors.line)
                    .font_family(colors.mono.clone())
                    .text_size(px(7.))
                    .text_color(colors.faint)
                    .child(SharedString::from(t!("welcome.ports_fixed"))),
            )
            .into_any_element()
    }

    fn more_hosts(&self, colors: &WelcomeColors, cx: &Context<Self>) -> Option<AnyElement> {
        let hidden = self.data.hidden_hosts();
        if hidden == 0 {
            return None;
        }

        Some(
            div()
                .id("welcome-more-hosts")
                .absolute()
                .left(relative(0.64))
                .top(relative(0.69))
                .flex()
                .items_center()
                .h(px(18.))
                .px(px(7.))
                .rounded(px(4.))
                .border_1()
                .border_color(colors.line)
                .bg(colors.chip)
                .cursor_pointer()
                .font_family(colors.mono.clone())
                .text_size(px(8.5))
                .text_color(colors.muted)
                .hover({
                    let border = colors.accent.opacity(0.5);
                    move |this| this.border_color(border)
                })
                .child(SharedString::from(t!(
                    "welcome.more_hosts",
                    n => hidden
                )))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(WelcomeEvent::ShowHosts)))
                .into_any_element(),
        )
    }

    fn footer(&self, colors: &WelcomeColors) -> AnyElement {
        h_flex()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .bottom(px(0.))
            .h(FOOTER_HEIGHT)
            .items_center()
            .justify_between()
            .gap(px(18.))
            .px(px(20.))
            .border_t_1()
            .border_color(colors.line_soft)
            .bg(colors.bg.opacity(0.82))
            .font_family(colors.mono.clone())
            .text_size(px(8.))
            .text_color(colors.faint)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().size(px(5.)).rounded_full().bg(colors.accent))
                    .child(footer_stat(
                        format!("{:02}", self.data.total_hosts),
                        SharedString::from(t!("welcome.foot_hosts")),
                        colors,
                    ))
                    .child(footer_stat(
                        format!("{:02}", self.data.total_groups),
                        SharedString::from(t!("welcome.foot_bundles")),
                        colors,
                    ))
                    .child(footer_stat(
                        format!("{:02} / 10", self.data.present_kinds()),
                        SharedString::from(t!("welcome.foot_ports")),
                        colors,
                    )),
            )
            .child(SharedString::from(t!("welcome.signature")))
            .into_any_element()
    }

    fn render_loom(
        &self,
        window: &Window,
        colors: &WelcomeColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let fibers = self
            .data
            .strands
            .iter()
            .map(|strand| FiberSpec {
                color: colors.tone(strand.tone),
                end_y: strand.end_y,
            })
            .collect::<Vec<_>>();
        let loom = WelcomeLoomElement::new(
            fibers,
            LoomColors {
                dot: colors.dot,
                origin: colors.origin,
                accent: colors.accent,
                fiber_glow: if colors.is_dark { 0.5 } else { 0.16 },
            },
        );

        let mut root = div()
            .size_full()
            .child(loom)
            .children(self.labels(colors, cx));

        if let Some(more) = self.more_hosts(colors, cx) {
            root = root.child(more);
        }

        root.child(self.rail(colors))
            .child(self.head(Self::title_size(window), colors, cx))
            .child(self.legend(colors))
            .child(
                div()
                    .absolute()
                    .left(CONTENT_LEFT)
                    .right(relative(ORIGIN_RIGHT))
                    .top(relative(PROMPT_TOP))
                    .child(self.prompt(colors, true, cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(CONTENT_LEFT)
                    .top(relative(HINT_TOP))
                    .child(self.hint(colors)),
            )
            .child(self.footer(colors))
            .into_any_element()
    }

    fn render_compact(&self, colors: &WelcomeColors, cx: &Context<Self>) -> AnyElement {
        let mut legend = v_flex().gap(px(8.));
        if self.is_empty() {
            legend = legend.child(
                div()
                    .text_size(px(11.))
                    .line_height(relative(1.6))
                    .text_color(colors.faint)
                    .child(SharedString::from(t!("welcome.note_empty"))),
            );
        } else {
            legend = legend.child(
                h_flex()
                    .flex_wrap()
                    .gap_x(px(14.))
                    .gap_y(px(6.))
                    .children(self.data.groups.iter().map(|group| {
                        h_flex()
                            .items_center()
                            .gap(px(6.))
                            .font_family(colors.mono.clone())
                            .text_size(px(9.))
                            .text_color(colors.muted)
                            .child(
                                div()
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(colors.tone(group.tone)),
                            )
                            .child(group.name.clone())
                            .child(
                                div()
                                    .text_color(colors.faint)
                                    .child(SharedString::from(format!("{}", group.count))),
                            )
                    }))
                    .when(self.data.hidden_hosts() > 0, |this| {
                        this.child(
                            div()
                                .font_family(colors.mono.clone())
                                .text_size(px(9.))
                                .text_color(colors.faint)
                                .child(SharedString::from(t!(
                                    "welcome.more_hosts",
                                    n => self.data.hidden_hosts()
                                ))),
                        )
                    }),
            );
        }

        let footer = h_flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .pt(px(10.))
            .border_t_1()
            .border_color(colors.line_soft)
            .font_family(colors.mono.clone())
            .text_size(px(8.))
            .text_color(colors.faint)
            .child(SharedString::from(format!(
                "{} {}  ·  {} {}  ·  {} / 10 {}",
                self.data.total_hosts,
                t!("welcome.foot_hosts"),
                self.data.total_groups,
                t!("welcome.foot_bundles"),
                self.data.present_kinds(),
                t!("welcome.foot_ports"),
            )))
            .child(SharedString::from(t!("welcome.signature")));

        v_flex()
            .size_full()
            .overflow_hidden()
            .p(px(24.))
            .gap(px(14.))
            .text_color(colors.fg)
            .child(self.eyebrow(colors))
            .child(self.title_block(px(34.), colors))
            .child(self.subtitle(colors))
            .child(self.actions(colors, cx))
            .child(legend)
            .child(div().flex_1())
            .child(self.prompt(colors, false, cx))
            .child(self.hint(colors))
            .child(footer)
            .into_any_element()
    }
}

impl EventEmitter<PanelEvent> for WelcomePanel {}
impl EventEmitter<WelcomeEvent> for WelcomePanel {}

impl Focusable for WelcomePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for WelcomePanel {
    fn panel_name(&self) -> &'static str {
        "WelcomePanel"
    }
}

impl Panel for WelcomePanel {
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_1()
            .child(SharedString::from(t!("welcome.title")))
            .child(
                Button::new("welcome-panel-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(t!("welcome.close"))
                    .accessibility_id(t!("welcome.close"))
                    .on_click(cx.listener(|_, _, _, cx| {
                        // 关闭按钮位于标签标题中，不能让这一下再触发标签选中。
                        cx.stop_propagation();
                        cx.emit(WelcomeEvent::Close);
                    })),
            )
    }

    fn title_suffix(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        Some(super::SessionGroupPanel::tab_bar_create_button(
            cx.entity_id(),
            cx,
        ))
    }
}

impl Render for WelcomePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let colors = WelcomeColors::new(cx);
        let full = viewport.width >= FULL_MIN_WIDTH && viewport.height >= FULL_MIN_HEIGHT;
        let content = if full {
            self.render_loom(window, &colors, cx)
        } else {
            self.render_compact(&colors, cx)
        };

        div()
            .id("welcome-panel")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(linear_gradient(
                180.,
                linear_color_stop(colors.bg, 0.),
                linear_color_stop(colors.bg2, 1.),
            ))
            .text_color(colors.fg)
            .child(content)
    }
}

/// 这一页要用的颜色。结构色跟主题走，品牌色按明暗取设计稿里那两档。
#[derive(Clone)]
struct WelcomeColors {
    bg: Hsla,
    bg2: Hsla,
    fg: Hsla,
    soft: Hsla,
    muted: Hsla,
    faint: Hsla,
    line: Hsla,
    line_soft: Hsla,
    panel: Hsla,
    chip: Hsla,
    accent: Hsla,
    coral: Hsla,
    teal: Hsla,
    sky: Hsla,
    origin: Hsla,
    dot: Hsla,
    is_dark: bool,
    mono: SharedString,
}

impl WelcomeColors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        let is_dark = theme.is_dark();
        let bg = theme.background;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let teal = if is_dark {
            palette::teal()
        } else {
            rgb(0x0f7a62).into()
        };
        let coral = if is_dark {
            palette::coral()
        } else {
            rgb(0xb06a4f).into()
        };
        let sky = if is_dark {
            palette::sky()
        } else {
            rgb(0x2f6f9e).into()
        };

        Self {
            bg,
            bg2: if is_dark {
                rgb(0x080a09).into()
            } else {
                rgb(0xf1f3f0).into()
            },
            fg,
            soft: fg.opacity(0.82),
            muted,
            faint: muted.opacity(0.62),
            line: theme.border,
            line_soft: theme.border.opacity(0.55),
            panel: fg.opacity(0.035),
            chip: bg.opacity(0.84),
            accent: teal,
            coral,
            teal,
            sky,
            origin: fg,
            dot: fg.opacity(if is_dark { 0.06 } else { 0.075 }),
            is_dark,
            mono: theme.mono_font_family.clone(),
        }
    }

    fn tone(&self, index: usize) -> Hsla {
        [self.coral, self.teal, self.sky][index % 3]
    }
}

/// 欢迎页左侧的快照。只留画得出来的东西：计数、最多三行图例、
/// 最多六根光纤。
#[derive(Clone, Debug, Default)]
struct WelcomeData {
    total_hosts: usize,
    total_groups: usize,
    kind_counts: [usize; 10],
    groups: Vec<WelcomeGroup>,
    strands: Vec<WelcomeStrand>,
}

#[derive(Clone, Debug)]
struct WelcomeGroup {
    name: SharedString,
    tone: usize,
    count: usize,
    mix: Vec<(HostKind, usize)>,
    more_kinds: usize,
}

#[derive(Clone, Debug)]
struct WelcomeStrand {
    host: Host,
    tone: usize,
    end_y: f32,
}

impl WelcomeData {
    fn build(groups: &[HostGroup]) -> Self {
        let total_hosts = groups.iter().map(|group| group.hosts.len()).sum();
        let total_groups = groups
            .iter()
            .filter(|group| !group.hosts.is_empty())
            .count();
        let mut kind_counts = [0usize; 10];
        for host in groups.iter().flat_map(|group| &group.hosts) {
            kind_counts[host.kind.index()] += 1;
        }

        let legend_groups = groups
            .iter()
            .enumerate()
            .filter(|(_, group)| !group.hosts.is_empty())
            .take(3)
            .map(|(group_index, group)| {
                let mut counts = [0usize; 10];
                for host in &group.hosts {
                    counts[host.kind.index()] += 1;
                }
                let mix = HostKind::ALL
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| counts[*index] > 0)
                    .take(3)
                    .map(|(index, kind)| (*kind, counts[index]))
                    .collect::<Vec<_>>();
                let kinds = counts.iter().filter(|count| **count > 0).count();
                WelcomeGroup {
                    name: group.name.clone(),
                    tone: group_index % 3,
                    count: group.hosts.len(),
                    mix,
                    more_kinds: kinds.saturating_sub(3),
                }
            })
            .collect::<Vec<_>>();

        // 按组轮流取，最多六台：先让三束颜色都出现，再在同一组里加深。
        let mut strands = Vec::new();
        let max_hosts = groups
            .iter()
            .map(|group| group.hosts.len())
            .max()
            .unwrap_or(0);
        'round_robin: for round in 0..max_hosts {
            for (group_index, group) in groups.iter().enumerate() {
                if group.hosts.is_empty() {
                    continue;
                }
                if let Some(host) = group.hosts.get(round) {
                    strands.push(WelcomeStrand {
                        host: host.clone(),
                        tone: group_index % 3,
                        end_y: 0.,
                    });
                    if strands.len() == 6 {
                        break 'round_robin;
                    }
                }
            }
        }

        // 光纤按协议行从上到下排，同一协议的主机在行心上下错开。
        strands.sort_by_key(|strand| strand.host.kind.index());
        let mut totals = [0usize; 10];
        for strand in &strands {
            totals[strand.host.kind.index()] += 1;
        }
        let mut ordinals = [0usize; 10];
        for strand in &mut strands {
            let index = strand.host.kind.index();
            strand.end_y = endpoint_y(index, ordinals[index], totals[index]);
            ordinals[index] += 1;
        }

        Self {
            total_hosts,
            total_groups,
            kind_counts,
            groups: legend_groups,
            strands,
        }
    }

    fn present_kinds(&self) -> usize {
        self.kind_counts.iter().filter(|count| **count > 0).count()
    }

    fn hidden_hosts(&self) -> usize {
        self.total_hosts.saturating_sub(self.strands.len())
    }
}

/// 动作药丸。设计稿里是一颗描边胶囊，不用主按钮的实底：
/// 这一页的主操作是下面那个提示符，三颗动作是并行的次入口。
fn action_button(
    id: &'static str,
    icon: impl Into<Icon>,
    label: SharedString,
    primary: bool,
    colors: &WelcomeColors,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let icon_color = if primary { colors.accent } else { colors.faint };
    let border = if primary {
        colors.accent.opacity(0.38)
    } else {
        colors.line
    };
    let hover_border = if primary {
        colors.accent.opacity(0.6)
    } else {
        colors.faint.opacity(0.5)
    };
    let hover_bg = colors.panel;

    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(border)
        .text_size(px(10.5))
        .text_color(colors.soft)
        .cursor_pointer()
        .hover(move |this| this.bg(hover_bg).border_color(hover_border))
        .child(Icon::new(icon).with_size(px(11.)).text_color(icon_color))
        .child(label)
        .on_click(on_click)
        .into_any_element()
}

fn key_hint(label: &'static str, colors: &WelcomeColors) -> AnyElement {
    div()
        .px(px(5.))
        .py(px(2.))
        .rounded(px(3.))
        .border_1()
        .border_color(colors.line)
        .text_size(px(8.))
        .text_color(colors.faint)
        .child(label)
        .into_any_element()
}

fn footer_stat(count: String, label: SharedString, colors: &WelcomeColors) -> AnyElement {
    h_flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .font_family(colors.mono.clone())
                .text_color(colors.muted)
                .child(SharedString::from(count)),
        )
        .child(label)
        .into_any_element()
}

/// 把一串文本里连续的 ASCII 数字找出来，用更亮的颜色与中等字重标出。
/// 副标题里的主机 / 分组 / 协议数都是真数，值得让眼睛先看到。
fn digit_highlights(text: &str, color: Hsla) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character.is_ascii_digit() {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            spans.push((begin..index, digit_style(color)));
        }
    }
    if let Some(begin) = start {
        spans.push((begin..text.len(), digit_style(color)));
    }
    spans
}

fn digit_style(color: Hsla) -> HighlightStyle {
    HighlightStyle {
        color: Some(color),
        font_weight: Some(FontWeight::MEDIUM),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "../../tests/ui/panels/welcome.rs"]
mod tests;
