//! A slider: the part of the track left of the handle fills in, and it is dragged from
//! anywhere on the track.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnimationExt, Bounds, Context, DispatchPhase, EventEmitter, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render,
    SpringAnimation, SpringConfig, SpringPlayback, Styled, Window, canvas, div, px,
};

use crate::ActiveTheme;

const HEIGHT: f32 = 40.;
const HANDLE: [f32; 2] = [4., 20.];
/// From the handle to the fill's right edge.
const HANDLE_INSET: f32 = 8.;
/// The fill is never narrower than the room the handle takes.
const HANDLE_ROOM: f32 = HANDLE_INSET + HANDLE[0] + HANDLE_INSET;
/// From the fill's right edge to the handle's centre.
const HANDLE_CENTRE: f32 = HANDLE_INSET + HANDLE[0] / 2.;
/// The handle grows a little while held.
const HANDLE_HELD: f32 = 26.;
const TICK: f32 = 3.;
/// The fill and handle trail the pointer a little.
const FOLLOW: SpringConfig = SpringConfig::new(300., 32., 1.);
const GRIP: SpringConfig = SpringConfig::new(600., 28., 1.);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SliderEvent {
    /// The value changed while dragging, by at least a step.
    Changed(f32),
    /// The handle was let go.
    Released(f32),
}

pub struct Slider {
    /// From 0 to 1, in whole steps.
    value: f32,
    step: f32,
    /// A tick on the track at every multiple of this.
    ticks: Option<f32>,
    dragging: bool,
    /// The track, where it was last drawn.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The track's width on the last render.
    drawn_width: f32,
}

impl EventEmitter<SliderEvent> for Slider {}

impl Slider {
    /// A slider from 0 to 1 that moves by `step`.
    pub fn new(value: f32, step: f32) -> Self {
        Self {
            value: snap(value, step),
            step,
            ticks: None,
            dragging: false,
            bounds: Rc::default(),
            drawn_width: 0.,
        }
    }

    pub fn with_ticks(mut self, every: f32) -> Self {
        self.ticks = Some(every);
        self
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.bounds.get();
        // Where the handle's centre goes, from 0 to 1.
        let travel = f32::from(bounds.size.width) - HANDLE_ROOM;
        if travel <= 0. {
            return;
        }
        let from = HANDLE_ROOM - HANDLE_CENTRE;
        let value = snap((f32::from(x - bounds.origin.x) - from) / travel, self.step);
        if value != self.value {
            self.value = value;
            cx.emit(SliderEvent::Changed(value));
            cx.notify();
        }
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        if self.dragging {
            self.dragging = false;
            cx.emit(SliderEvent::Released(self.value));
            cx.notify();
        }
    }
}

fn snap(value: f32, step: f32) -> f32 {
    ((value.clamp(0., 1.) / step).round() * step).clamp(0., 1.)
}

impl Render for Slider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let width = f32::from(self.bounds.get().size.width);
        let travel = (width - HANDLE_ROOM).max(0.);
        let fill = px(HANDLE_ROOM + self.value * travel);
        // Measured or resized: the fill jumps there instead of sliding from the old scale.
        let playback = if width == self.drawn_width {
            SpringPlayback::Running
        } else {
            SpringPlayback::Completed
        };
        self.drawn_width = width;
        let follow = SpringAnimation::new(FOLLOW).to(fill).playback(playback);
        // Where the handle's centre sits at each tick's value; none until the track is measured.
        let ticks = self
            .ticks
            .filter(|_| travel > 0.)
            .into_iter()
            .flat_map(|every| {
                let count = (1. / every).round() as usize;
                (0..=count).map(move |i| i as f32 / count as f32)
            })
            .map(move |value| HANDLE_ROOM - HANDLE_CENTRE + value * travel);
        let bounds = self.bounds.clone();
        let this = cx.entity();

        div()
            .id("slider")
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .rounded(theme.metrics.control_radius)
            .bg(colors.control)
            .overflow_hidden()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.dragging = true;
                    this.drag_to(event.position.x, cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .rounded(theme.metrics.control_radius)
                    .bg(colors.control_hover)
                    .with_spring("fill", follow.clone(), |fill, width| fill.w(width)),
            )
            .children(ticks.map(|centre| {
                div()
                    .absolute()
                    .left(px(centre - TICK / 2.))
                    .top(px((HEIGHT - TICK) / 2.))
                    .size(px(TICK))
                    .rounded_full()
                    .bg(colors.text_faint)
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(HANDLE[0]))
                    .flex()
                    .items_center()
                    .child(div().w_full().rounded_full().bg(colors.knob).with_spring(
                        "grip",
                        SpringAnimation::new(GRIP).to(self.dragging),
                        |grip, held| grip.h(px(held.interpolate(HANDLE[1], HANDLE_HELD))),
                    ))
                    .with_spring("handle", follow, |handle, fill| {
                        handle.left(fill - px(HANDLE_INSET + HANDLE[0]))
                    }),
            )
            .child(
                canvas(
                    move |bounds, _, _| bounds,
                    move |track, _, window, _| {
                        // Measured only now: draw again with the fill and ticks to scale.
                        if bounds.replace(track) != track {
                            window.refresh();
                        }
                        let moved = this.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            moved.update(cx, |slider, cx| {
                                if !slider.dragging {
                                    return;
                                }
                                // Let go outside the window: no mouse up arrives.
                                if event.pressed_button != Some(MouseButton::Left) {
                                    slider.release(cx);
                                } else {
                                    slider.drag_to(event.position.x, cx);
                                }
                            });
                        });
                        let released = this;
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Bubble {
                                released.update(cx, |slider, cx| slider.release(cx));
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_snap_to_steps_within_the_range() {
        assert!((snap(0.47, 0.05) - 0.45).abs() < 1e-6);
        assert_eq!(snap(-1., 0.05), 0.);
        assert_eq!(snap(1.2, 0.05), 1.);
    }
}
