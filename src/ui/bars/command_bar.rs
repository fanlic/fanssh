//! 标题栏正中的一体命令栏：左边命令中心，右边本地 Shell。
//!
//! 版式：320 × 24 的一颗胶囊，一条 1px 分隔线把它分成搜索段与终端段。
//! 搜索段看起来像输入框，实则是按钮，点开命令面板；终端段点开本机 PTY。
//! 机器上有 WSL 发行版时，终端段右侧再长出 16px caret（整段 50px），
//! caret 向下拉开发行版菜单；没有 WSL 就保持 34px 的单粒。
//!
//! 用的是 `Button`（`gpui_kit::component` 的样式组件），不是手写可点击 div。
//! 菜单挂 `Anchor::TopRight`：右缘与胶囊右缘对齐，向下展开、向左生长，
//! 不会被右侧窗口按钮裁掉。快捷键提示由调用方传进来，与真实按键绑定同源。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    kbd::Kbd,
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui_kit::{
    Anchor, App, ClickEvent, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::ui::theme::{AppIcon, palette};
use rust_i18n::t;

/// 胶囊总宽。它与标题栏中轴绑定，宽度不随内部内容变。
const BAR_WIDTH: Pixels = px(320.);

/// 胶囊总高。比标题栏的 34px 矮一圈，上下各留 5px 呼吸。
const BAR_HEIGHT: Pixels = px(24.);

/// 搜索段的左右内边距。
const SEARCH_PADDING_X: Pixels = px(8.);

const SEARCH_ICON_SIZE: Pixels = px(14.);
const TERMINAL_ICON_SIZE: Pixels = px(15.);
const CARET_ICON_SIZE: Pixels = px(10.);

/// 分段高度：24 的外高减去上下各 1px 边框。
///
/// 必须给确定值，不能用 `h_full()`：caret 外面包着 `DropdownMenuPopover` 的
/// 触发器，百分比高度按触发器内容结算（只剩 14px），按下态就缩成一小块灰，
/// 上下不贴胶囊。
const SEGMENT_HEIGHT: Pixels = px(22.);

/// 无 WSL 时终端段（整颗图标按钮）的宽度，和视觉稿的 34px 一致。
const SHELL_WIDTH: Pixels = px(34.);

/// 有 WSL 时图标那一半的宽度：把分割线让到视觉稿的 27px 处，加上 23px
/// 的 caret 仍是 50px。
const SHELL_WIDTH_WITH_MENU: Pixels = px(27.);

/// 有 WSL 时 caret 那一半的宽度（分割线在它左沿，chevron 右边留 8px）。
const CARET_WIDTH: Pixels = px(23.);

/// 分隔线与 caret 内竖线的高度。胶囊内容高 22，上下各留 4px。
const DIVIDER_HEIGHT: Pixels = px(14.);

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type DistroHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// 标题栏中间的一体命令栏：搜索段 + 1px 分隔线 + 本地 Shell 段。
#[derive(IntoElement)]
pub struct CommandBar {
    shortcut: Option<Kbd>,
    on_search: Option<Handler>,
    on_shell: Option<Handler>,
    wsl_distros: Vec<String>,
    on_wsl: Option<DistroHandler>,
}

impl CommandBar {
    pub fn new() -> Self {
        Self {
            shortcut: None,
            on_search: None,
            on_shell: None,
            wsl_distros: Vec::new(),
            on_wsl: None,
        }
    }

    /// 显示在搜索段右端的快捷键提示。没有绑定就不显示。
    pub fn shortcut(mut self, shortcut: Option<Kbd>) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// 点搜索段，也就是唤出命令面板。
    pub fn on_search(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_search = Some(Rc::new(handler));
        self
    }

    /// 点终端段，开默认的本地 Shell。
    pub fn on_shell(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_shell = Some(Rc::new(handler));
        self
    }

    /// 设置 WSL 发行版与选中回调。
    ///
    /// 发行版表为空时终端段保持单粒，不出现 caret，也就没有这份菜单。
    pub fn wsl_shells(
        mut self,
        distros: Vec<String>,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wsl_distros = distros;
        self.on_wsl = Some(Rc::new(handler));
        self
    }
}

impl Default for CommandBar {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for CommandBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            shortcut,
            on_search,
            on_shell,
            wsl_distros,
            on_wsl,
        } = self;

        let has_wsl = !wsl_distros.is_empty();
        // 没有 WSL 时终端段是一颗 34px 的图标按钮；有 WSL 时拆成 27 + 23，
        // 图标离分割线近一点，chevron 才不会顶到胶囊右边。
        let shell_width = if has_wsl {
            SHELL_WIDTH_WITH_MENU
        } else {
            SHELL_WIDTH
        };
        // 菜单的开合只用来给两半终端段上按下态；菜单本身由 popover 管。
        let menu_open = window.use_keyed_state("title-bar-shell-menu-open", cx, |_, _| false);
        let is_open = has_wsl && *menu_open.read(cx);

        let idle = palette::idle(cx);
        let hover = palette::surface_strong(cx);
        let search_hover = palette::surface(cx);
        let foreground = if is_open { cx.theme().foreground } else { idle };
        let background = cx.theme().background;
        let border = cx.theme().border;
        let radius = cx.theme().radius;

        let search_variant = ButtonCustomVariant::new(cx)
            .color(background)
            .foreground(idle)
            .hover(search_hover)
            .active(hover);
        let shell_variant = ButtonCustomVariant::new(cx)
            .color(background)
            .foreground(foreground)
            .hover(hover)
            .active(hover);

        let search = {
            let on_search = on_search.clone();
            Button::new("title-bar-command-search")
                .custom(search_variant)
                .small()
                .flex_1()
                .h(SEGMENT_HEIGHT)
                .min_w_0()
                .px(SEARCH_PADDING_X)
                .py(px(0.))
                .rounded(px(0.))
                .tooltip(t!("command_center.search"))
                .accessibility_id(t!("command_center.open"))
                .accessibility_label(t!("command_center.open"))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            h_flex()
                                .min_w_0()
                                .items_center()
                                .gap_1p5()
                                .child(Icon::new(IconName::Search).with_size(SEARCH_ICON_SIZE))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .child(SharedString::from(t!("command_center.search"))),
                                ),
                        )
                        .children(shortcut.map(|kbd| kbd.outline().py(px(1.)))),
                )
                .when_some(on_search, |this, handler| {
                    this.on_click(move |event, window, cx| handler(event, window, cx))
                })
        };

        let shell = {
            let on_shell = on_shell.clone();
            Button::new("title-bar-local-shell")
                .custom(shell_variant)
                .small()
                .w(shell_width)
                .h(SEGMENT_HEIGHT)
                .flex_shrink_0()
                .px(px(0.))
                .py(px(0.))
                .rounded(px(0.))
                .tooltip(t!("workspace.local_shell_tooltip"))
                .accessibility_id(t!("workspace.local_shell_a11y"))
                .accessibility_label(t!("workspace.local_shell"))
                .open(is_open)
                .child(Icon::new(AppIcon::Terminal).with_size(TERMINAL_ICON_SIZE))
                .when_some(on_shell, |this, handler| {
                    this.on_click(move |event, window, cx| handler(event, window, cx))
                })
        };

        let caret = has_wsl.then(|| {
            let menu_on_shell = on_shell.clone();
            let menu_on_wsl = on_wsl.clone();
            let menu_distros = wsl_distros.clone();
            let menu_open_state = menu_open.clone();
            let menu = move |mut menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                if let Some(handler) = menu_on_shell.clone() {
                    menu = menu.item(
                        PopupMenuItem::new(t!("workspace.local_shell"))
                            .icon(Icon::new(AppIcon::Terminal))
                            .on_click(move |event, window, cx| handler(event, window, cx)),
                    );
                    menu = menu.separator();
                }
                for distro in &menu_distros {
                    let handler = menu_on_wsl.clone();
                    let label = distro.clone();
                    let distro = distro.clone();
                    menu = menu.item(
                        PopupMenuItem::new(t!("terminal.wsl_shell", distro => label)).on_click(
                            move |_, window, cx| {
                                if let Some(handler) = &handler {
                                    handler(&distro, window, cx);
                                }
                            },
                        ),
                    );
                }
                menu
            };

            Button::new("title-bar-shell-menu")
                .custom(shell_variant)
                .small()
                .w(CARET_WIDTH)
                .h(SEGMENT_HEIGHT)
                .flex_shrink_0()
                .px(px(0.))
                .py(px(0.))
                .rounded(px(0.))
                .open(is_open)
                .accessibility_label(t!("workspace.local_shell_menu_tooltip"))
                .child(
                    // 从左边排：竖线贴着 caret 左沿，chevron 后面留 8px 呼吸。
                    h_flex()
                        .w_full()
                        .h_full()
                        .items_center()
                        .gap(px(4.))
                        .child(div().w(px(1.)).h(DIVIDER_HEIGHT).bg(border))
                        .child(Icon::new(IconName::ChevronDown).with_size(CARET_ICON_SIZE)),
                )
                .dropdown_menu_with_anchor(Anchor::TopRight, menu)
                .on_open_change(move |open, _, cx| {
                    menu_open_state.update(cx, |state, cx| {
                        *state = *open;
                        cx.notify();
                    });
                })
        });

        h_flex()
            .id("title-bar-command-bar")
            .h(BAR_HEIGHT)
            .w(BAR_WIDTH)
            .flex_shrink_0()
            .items_center()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(background)
            .overflow_hidden()
            // 标题栏空白处按住是拖窗口；这一整颗是按钮，不能顺手把窗口拖走。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(search)
            .child(div().w(px(1.)).h(DIVIDER_HEIGHT).flex_shrink_0().bg(border))
            .child(shell)
            .children(caret)
    }
}
