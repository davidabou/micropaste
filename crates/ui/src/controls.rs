//! Small controls for settings: a switch, a segmented choice and a button.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnimationExt, AnimationPhase, App, Bounds, Div, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, SharedString, SpringAnimation,
    SpringConfig, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::ActiveTheme;

const SWITCH: [f32; 2] = [34., 20.];
const KNOB: f32 = 14.;
const KNOB_INSET: f32 = 3.;
/// Critically damped: no bounce.
const SWITCH_SPRING: SpringConfig = SpringConfig::new(520., 46., 1.);
const SEGMENT_HEIGHT: f32 = 28.;
const SEGMENT_INSET: f32 = 2.;
const SEGMENT_PADDING: f32 = 10.;
const SEGMENT_SPRING: SpringConfig = SpringConfig::new(380., 30., 1.);
const BUTTON_HEIGHT: f32 = 30.;
const BUTTON_PADDING: f32 = 12.;
const CONTROL_TEXT: f32 = 12.;

/// An on/off switch: `on_toggle` gets the new state.
pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    cx: &App,
    on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let travel = SWITCH[0] - KNOB - 2. * KNOB_INSET;
    div()
        .id(id)
        .flex_none()
        .w(px(SWITCH[0]))
        .h(px(SWITCH[1]))
        .rounded_full()
        .cursor_pointer()
        .bg(colors.control)
        .hover(|track| track.bg(colors.control_hover))
        .on_click(move |_, window, cx| on_toggle(!on, window, cx))
        .child(
            div()
                .absolute()
                .size_full()
                .rounded_full()
                .bg(colors.control_on)
                .with_spring(
                    "fill",
                    SpringAnimation::new(SWITCH_SPRING).to(on),
                    |fill, phase| fill.opacity(phase.0.clamp(0., 1.)),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px((SWITCH[1] - KNOB) / 2.))
                .size(px(KNOB))
                .rounded_full()
                .with_spring(
                    "knob",
                    SpringAnimation::new(SWITCH_SPRING).to(on),
                    move |knob, phase| {
                        knob.left(px(KNOB_INSET + travel * phase.0))
                            .bg(phase.interpolate_clamped(colors.knob, colors.control_on_text))
                    },
                ),
        )
}

/// One choice among a few, side by side: `on_select` gets the chosen value.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    options: &[(T, SharedString)],
    selected: T,
    window: &mut Window,
    cx: &mut App,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let colors = cx.theme().colors;
    let radius = cx.theme().metrics.control_radius;
    let id = id.into();
    // Where the segments were last drawn, for the pill sliding behind the chosen one.
    let drawn = window
        .use_keyed_state(id.clone(), cx, |_, _| {
            Rc::new(RefCell::new(Vec::<Bounds<Pixels>>::new()))
        })
        .read(cx)
        .clone();
    let (lefts, widths): (Vec<f32>, Vec<f32>) = {
        let drawn = drawn.borrow();
        let first = drawn.first().map_or(px(0.), |segment| segment.origin.x);
        drawn
            .iter()
            .map(|segment| {
                (
                    f32::from(segment.origin.x - first),
                    f32::from(segment.size.width),
                )
            })
            .unzip()
    };
    // Nothing measured on the first frame: the chosen segment is filled in by itself.
    let measured = widths.len() == options.len();
    let chosen = options.iter().position(|(value, _)| *value == selected);
    let pill = measured && chosen.is_some();
    let options = options.to_vec();
    let count = options.len();
    let on_select = Rc::new(on_select);
    let inner = div()
        .relative()
        .flex()
        .h_full()
        .gap(px(SEGMENT_INSET))
        .on_children_prepainted(move |bounds, window, _| {
            // The segments come last, after the pill.
            let segments = &bounds[bounds.len().saturating_sub(count)..];
            let mut drawn = drawn.borrow_mut();
            if drawn.as_slice() != segments {
                *drawn = segments.to_vec();
                window.refresh();
            }
        });

    div()
        .id(id.clone())
        .flex_none()
        .h(px(SEGMENT_HEIGHT))
        .p(px(SEGMENT_INSET))
        .rounded(radius)
        .bg(colors.control)
        .child(inner.with_spring(
            "pill",
            SpringAnimation::new(SEGMENT_SPRING).to(chosen.unwrap_or_default() as f32),
            move |inner, phase| {
                inner
                    .when(pill, |inner| {
                        inner.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(along(&lefts, phase)))
                                .w(px(along(&widths, phase)))
                                .rounded(radius - px(SEGMENT_INSET))
                                .bg(colors.control_on),
                        )
                    })
                    .children(options.into_iter().enumerate().map(|(i, (value, label))| {
                        let is_chosen = chosen == Some(i);
                        // How much of the pill is behind this segment.
                        let covered = if pill {
                            (1. - (phase - i as f32).abs()).clamp(0., 1.)
                        } else {
                            f32::from(u8::from(is_chosen))
                        };
                        let on_select = on_select.clone();
                        div()
                            .id(ElementId::NamedInteger(id.clone(), i as u64))
                            .flex()
                            .items_center()
                            .px(px(SEGMENT_PADDING))
                            .rounded(radius - px(SEGMENT_INSET))
                            .text_size(px(CONTROL_TEXT))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(
                                AnimationPhase(covered)
                                    .interpolate(colors.text_muted, colors.control_on_text),
                            )
                            .when(is_chosen && !pill, |segment| segment.bg(colors.control_on))
                            .when(!is_chosen, |segment| {
                                segment
                                    .cursor_pointer()
                                    .hover(|segment| segment.text_color(colors.text))
                                    .on_click(move |_, window, cx| on_select(value, window, cx))
                            })
                            .child(label)
                    }))
            },
        ))
}

/// The value at a fractional index, carried on past both ends.
fn along(values: &[f32], phase: f32) -> f32 {
    match values {
        [] => 0.,
        [only] => *only,
        _ => {
            let i = (phase.max(0.) as usize).min(values.len() - 2);
            values[i] + (values[i + 1] - values[i]) * (phase - i as f32)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonStyle {
    Normal,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    style: ButtonStyle,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let (text, background, hover): (Hsla, Hsla, Hsla) = match style {
        ButtonStyle::Normal => (colors.text, colors.control, colors.control_hover),
        ButtonStyle::Danger => (
            colors.danger,
            colors.danger_background,
            colors.danger_background.opacity(1.6),
        ),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PADDING))
        .rounded(cx.theme().metrics.control_radius)
        .cursor_pointer()
        .text_size(px(CONTROL_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .bg(background)
        .hover(move |button| button.bg(hover))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fractional_index_falls_between_neighbours() {
        let values = [0., 10., 30.];
        for (phase, expected) in [(0.5, 5.), (1.5, 20.), (2.1, 32.), (-0.1, -1.)] {
            assert!((along(&values, phase) - expected).abs() < 1e-4);
        }
        assert_eq!(along(&[7.], 3.), 7.);
    }
}
