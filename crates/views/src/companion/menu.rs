//! The menu a right click opens in the panel, on a clip or on a collection's tab.

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use state::{ClipId, CollectionId};
use ui::ActiveTheme;

use super::Companion;
use super::rig::Rig;

const WIDTH: f32 = 176.;
const PADDING: f32 = 4.;
const ITEM_HEIGHT: f32 = 28.;
const ITEM_RADIUS: f32 = 6.;
const RADIUS: f32 = 10.;
const TEXT_SIZE: f32 = 12.;
/// Kept off the panel's edges when the click is close to one.
const MARGIN: f32 = 6.;
/// It drops this far into place as it fades in.
const DROP: f32 = -4.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Clip(ClipId),
    Collection(CollectionId),
}

pub struct Menu {
    pub target: Target,
    /// Where it was opened, from the panel content's corner.
    pub at: [f32; 2],
    /// Delete was clicked once: the next click deletes.
    pub confirming: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Paste(ClipId),
    Favorite(ClipId, bool),
    Remove(ClipId),
    Rename(CollectionId),
    Delete(CollectionId),
}

pub struct Item {
    pub label: SharedString,
    pub action: Action,
    pub danger: bool,
}

impl Item {
    pub fn new(label: impl Into<SharedString>, action: Action) -> Self {
        Self {
            label: label.into(),
            action,
            danger: false,
        }
    }

    pub fn danger(label: impl Into<SharedString>, action: Action) -> Self {
        Self {
            danger: true,
            ..Self::new(label, action)
        }
    }
}

/// The menu over a backdrop that takes the clicks around it, and closes it.
pub fn render(
    menu: &Menu,
    items: Vec<Item>,
    rig: &Rig,
    size: [f32; 2],
    cx: &Context<Companion>,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let height = items.len() as f32 * ITEM_HEIGHT + 2. * PADDING;
    let left = menu.at[0].min(size[0] - WIDTH - MARGIN).max(MARGIN);
    let top = menu.at[1].min(size[1] - height - MARGIN).max(MARGIN);
    let shown = rig.menu.value();
    let items = items.into_iter().enumerate().map(|(i, item)| {
        let action = item.action;
        let hover = if item.danger {
            colors.danger_background
        } else {
            colors.row_hover
        };
        div()
            .id(("menu-item", i))
            .h(px(ITEM_HEIGHT))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(ITEM_RADIUS))
            .cursor_pointer()
            .whitespace_nowrap()
            .text_color(if item.danger {
                colors.danger
            } else {
                colors.text
            })
            .hover(move |item| item.bg(hover))
            .on_click(cx.listener(move |this, _, window, cx| this.run(action, window, cx)))
            .child(div().truncate().child(item.label))
    });
    div()
        .id("menu-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.close_menu()),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, _, _, _| this.close_menu()),
        )
        .on_scroll(cx.listener(|this, _, _, _| this.close_menu()))
        .child(
            div()
                .id("menu")
                .absolute()
                .left(px(left))
                .top(px(top + DROP * (1. - shown)))
                .w(px(WIDTH))
                .p(px(PADDING))
                .opacity(shown.clamp(0., 1.))
                .rounded(px(RADIUS))
                .bg(colors.bubble)
                .border_1()
                .border_color(colors.bubble_border)
                .text_size(px(TEXT_SIZE))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .children(items),
        )
}
