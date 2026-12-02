//! 会话组顶栏右端的「更多」操作菜单。
//!
//! 菜单分两段，中间用分隔线断开：上面是作用于当前组内终端的维护动作
//! （重命名、重连断开主机、全部清屏），下面是改变分组本身的动作
//! （解散回独立标签、关闭并断开全部）。解散不断线，关闭才断开。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui_kit::{
    Anchor, App, Context, ElementId, Hsla, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Window, div, px,
};
use rust_i18n::t;

use crate::ui::theme::{AppIcon, palette};

const MENU_MIN_WIDTH: Pixels = px(216.);
const ICON_SIZE: Pixels = px(12.);

/// 会话组菜单里的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionGroupAction {
    /// 重命名当前会话组。
    Rename,
    /// 重连组内所有当前已断开的主机。
    ReconnectOffline,
    /// 清空组内全部终端屏幕。
    ClearAll,
    /// 解散会话组：把所有成员还原为独立标签页，保持连接不断开。
    Ungroup,
    /// 关闭整个会话组并断开组内全部会话。
    CloseGroup,
}

impl SessionGroupAction {
    const MAINTAIN: [Self; 3] = [Self::Rename, Self::ReconnectOffline, Self::ClearAll];
    const LIFECYCLE: [Self; 2] = [Self::Ungroup, Self::CloseGroup];

    fn label(self) -> SharedString {
        match self {
            Self::Rename => t!("session_group.menu_rename"),
            Self::ReconnectOffline => t!("session_group.menu_reconnect_offline"),
            Self::ClearAll => t!("session_group.menu_clear_all"),
            Self::Ungroup => t!("session_group.menu_ungroup"),
            Self::CloseGroup => t!("session_group.menu_close_group"),
        }
        .into()
    }

    fn icon(self) -> Icon {
        match self {
            Self::Rename => Icon::new(AppIcon::Pencil),
            Self::ReconnectOffline => Icon::new(AppIcon::RefreshCw),
            Self::ClearAll => Icon::new(AppIcon::Trash),
            Self::Ungroup => Icon::new(AppIcon::Ungroup),
            Self::CloseGroup => Icon::new(IconName::Close),
        }
    }

    fn tone(self, cx: &App) -> Hsla {
        match self {
            Self::Rename => palette::sky(),
            Self::ReconnectOffline => palette::teal(),
            Self::ClearAll => palette::idle(cx),
            Self::Ungroup => palette::amber(),
            Self::CloseGroup => cx.theme().danger,
        }
    }

    fn destructive(self) -> bool {
        matches!(self, Self::CloseGroup)
    }

    fn menu_item(
        self,
        has_offline: bool,
        on_action: &Option<SessionGroupActionHandler>,
        cx: &App,
    ) -> PopupMenuItem {
        let label = self.label();
        let disabled = matches!(self, Self::ReconnectOffline) && !has_offline;
        let base = if self.destructive() {
            let danger = cx.theme().danger;
            PopupMenuItem::element(move |_, _| div().text_color(danger).child(label.clone()))
        } else {
            PopupMenuItem::new(label)
        };
        let mut item = base
            .icon(self.icon().text_color(self.tone(cx)))
            .disabled(disabled);
        if let Some(handler) = on_action.clone() {
            item = item.on_click(move |_, window, cx| handler(&self, window, cx));
        }
        item
    }
}

/// 菜单回调。
pub type SessionGroupActionHandler = Rc<dyn Fn(&SessionGroupAction, &mut Window, &mut App)>;

/// 会话组顶栏的 `⋮` 下拉菜单按钮。
#[derive(IntoElement)]
pub struct SessionGroupMenu {
    id: ElementId,
    has_offline: bool,
    on_action: Option<SessionGroupActionHandler>,
}

impl SessionGroupMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            has_offline: false,
            on_action: None,
        }
    }

    /// 组内是否存在已断开的主机（决定「重连断开主机」一项是否可点）。
    pub fn has_offline(mut self, has_offline: bool) -> Self {
        self.has_offline = has_offline;
        self
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&SessionGroupAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn items(
        has_offline: bool,
        on_action: Option<SessionGroupActionHandler>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        move |menu, _, cx| {
            let menu = SessionGroupAction::MAINTAIN
                .iter()
                .fold(menu.min_w(MENU_MIN_WIDTH), |menu, action| {
                    menu.item(action.menu_item(has_offline, &on_action, cx))
                });
            SessionGroupAction::LIFECYCLE
                .iter()
                .fold(menu.separator(), |menu, action| {
                    menu.item(action.menu_item(has_offline, &on_action, cx))
                })
        }
    }
}

impl RenderOnce for SessionGroupMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = t!("menu.more");
        Button::new(self.id)
            .ghost()
            .xsmall()
            .icon(
                Icon::new(IconName::EllipsisVertical)
                    .with_size(ICON_SIZE)
                    .text_color(palette::idle(cx)),
            )
            .tooltip(label.clone())
            .accessibility_id(label)
            .dropdown_menu_with_anchor(
                Anchor::TopRight,
                Self::items(self.has_offline, self.on_action),
            )
    }
}
