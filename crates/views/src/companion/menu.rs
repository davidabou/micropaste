//! The menu a right click opens in the panel, on a clip or on a collection's tab.

use std::time::{Duration, Instant};

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, point, prelude::FluentBuilder, px,
};
use state::{ClipId, CollectionId};
use ui::{ActiveTheme, IconName, icon};

use super::Companion;

const WIDTH: f32 = 176.;
const PADDING: f32 = 4.;
const ITEM_HEIGHT: f32 = 28.;
const ITEM_RADIUS: f32 = 6.;
const ITEM_PADDING: f32 = 8.;
const RADIUS: f32 = 10.;
const TEXT_SIZE: f32 = 12.;
const ICON: f32 = 12.;
const ICON_GAP: f32 = 8.;
/// Kept off the panel's edges when the click is close to one.
const MARGIN: f32 = 6.;
// Opening, it grows from a little smaller and comes from a little toward where it was opened;
// closing, it shrinks less and goes back half as far. Timed, without a spring.
const OPEN: Duration = Duration::from_millis(200);
const OPEN_FADE: Duration = Duration::from_millis(120);
const OPEN_SCALE: f32 = 0.94;
const OPEN_TRAVEL: f32 = 6.;
pub const CLOSE: Duration = Duration::from_millis(120);
const CLOSE_SCALE: f32 = 0.97;
const CLOSE_TRAVEL: f32 = 3.;
/// `cubic-bezier(0.16, 1, 0.3, 1)`, as in CSS.
const CURVE: [f32; 4] = [0.16, 1., 0.3, 1.];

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
    pub items: Vec<Item>,
    pub opened_at: Instant,
    /// Once closed, it stays a moment for its way out.
    pub closed_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Paste(ClipId),
    Copy(ClipId),
    Details(ClipId),
    Favorite(ClipId, bool),
    Remove(ClipId),
    Rename(CollectionId),
    Delete(CollectionId),
}

pub struct Item {
    pub icon: IconName,
    pub label: SharedString,
    pub action: Action,
    pub danger: bool,
}

impl Item {
    pub fn new(icon: IconName, label: impl Into<SharedString>, action: Action) -> Self {
        Self {
            icon,
            label: label.into(),
            action,
            danger: false,
        }
    }

    pub fn danger(icon: IconName, label: impl Into<SharedString>, action: Action) -> Self {
        Self {
            danger: true,
            ..Self::new(icon, label, action)
        }
    }
}

/// The menu, kept inside the panel. It grows out of where it was opened and fades in, then
/// shrinks a little as it fades out once closed, when it no longer takes the mouse.
pub fn render(menu: &Menu, size: [f32; 2], cx: &Context<Companion>) -> impl IntoElement {
    let colors = cx.theme().colors;
    let height = menu.items.len() as f32 * ITEM_HEIGHT + 2. * PADDING;
    let left = menu.at[0].min(size[0] - WIDTH - MARGIN).max(MARGIN);
    let top = menu.at[1].min(size[1] - height - MARGIN).max(MARGIN);
    let closing = menu.closed_at.is_some();
    let (opacity, scale, offset) = match menu.closed_at {
        None => {
            let elapsed = menu.opened_at.elapsed();
            let grown = ease_out(progress(elapsed, OPEN));
            (
                ease_out(progress(elapsed, OPEN_FADE)),
                OPEN_SCALE + (1. - OPEN_SCALE) * grown,
                OPEN_TRAVEL * (1. - grown),
            )
        }
        Some(closed_at) => {
            let gone = ease_out(progress(closed_at.elapsed(), CLOSE));
            (
                1. - gone,
                1. - (1. - CLOSE_SCALE) * gone,
                CLOSE_TRAVEL * gone,
            )
        }
    };
    // It grows from its edge on the side it was opened from, under the cursor or the tab.
    let origin_x = (menu.at[0] - left).clamp(0., WIDTH) / WIDTH;
    let origin_y = if menu.at[1] > top { 1. } else { 0. };
    let toward = if origin_y == 0. { -1. } else { 1. };
    let items = menu.items.iter().enumerate().map(|(i, item)| {
        let action = item.action;
        let hover = if item.danger {
            colors.danger_background
        } else {
            colors.row_hover
        };
        let color = if item.danger {
            colors.danger
        } else {
            colors.text
        };
        div()
            .id(("menu-item", i))
            .h(px(ITEM_HEIGHT))
            .px(px(ITEM_PADDING))
            .flex()
            .items_center()
            .gap(px(ICON_GAP))
            .rounded(px(ITEM_RADIUS))
            .whitespace_nowrap()
            .text_color(color)
            .when(!closing, |row| {
                row.cursor_pointer()
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.run(action, window, cx)))
            })
            .child(icon(item.icon, color).flex_none().size(px(ICON)))
            .child(div().truncate().child(item.label.clone()))
    });
    div()
        .id(("menu", closing as usize))
        .absolute()
        .left(px(left))
        .top(px(top + toward * offset))
        // Off the pixel grid, it glides to rest instead of sitting on its last pixel.
        .pixel_snap(false)
        .w(px(WIDTH))
        .p(px(PADDING))
        .opacity(opacity.clamp(0., 1.))
        .layer_scale(scale)
        .layer_scale_origin(point(origin_x, origin_y))
        .rounded(px(RADIUS))
        .bg(colors.menu)
        .border_1()
        .border_color(colors.bubble_border)
        .text_size(px(TEXT_SIZE))
        // A click outside closes it and still reaches what is under: the capture phase runs
        // first, so a right click on another tab opens that tab's menu.
        .when(!closing, |menu| {
            menu.occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, _| this.close_menu()))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        })
        .children(items)
}

/// From 0 to 1 over `duration`.
fn progress(elapsed: Duration, duration: Duration) -> f32 {
    (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.)
}

/// Along `CURVE`: quick to leave, long to settle.
fn ease_out(x: f32) -> f32 {
    let [x1, y1, x2, y2] = CURVE;
    let bezier = |t: f32, a: f32, b: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    // The curve's x grows with t: halve the range until it lands on x.
    let (mut low, mut high) = (0., 1.);
    for _ in 0..24 {
        let t = (low + high) / 2.;
        if bezier(t, x1, x2) < x {
            low = t;
        } else {
            high = t;
        }
    }
    bezier((low + high) / 2., y1, y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_runs_from_0_to_1_and_leaves_fast() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        assert!(ease_out(0.25) > 0.75);
        let samples: Vec<f32> = (0..=20).map(|i| ease_out(i as f32 / 20.)).collect();
        assert!(samples.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}
