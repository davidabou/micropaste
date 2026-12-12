//! The open panel's content: header, clip rows and key hints, each fading in on its own spring.

use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder, px, rgb,
};
use ui::ActiveTheme;

use super::Companion;
use super::rig::{Reveal, Rig};

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    Link,
    Color(u32),
}

pub struct Clip {
    pub text: &'static str,
    pub kind: Kind,
}

// Placeholder rows until clips come from storage.
pub const SAMPLE_CLIPS: [Clip; 3] = [
    Clip {
        text: "Pasted by Micropaste",
        kind: Kind::Text,
    },
    Clip {
        text: "https://github.com/zed-industries/zed",
        kind: Kind::Link,
    },
    Clip {
        text: "#7C5CFF",
        kind: Kind::Color(0x7c5cff),
    },
];

// Content sits inside the body's 1 px border.
pub const BORDER: f32 = 1.;
const HEADER_INSET: (f32, f32) = (16., 72.);
const TITLE_SIZE: f32 = 14.;
const LIST_TOP: f32 = 56.;
const LIST_INSET: f32 = 6.;
pub const ROW_PITCH: f32 = 50.;
const ROW_HEIGHT: f32 = 46.;
const TILE: f32 = 30.;
const TILE_RADIUS: f32 = 8.;
const ROW_TEXT_SIZE: f32 = 12.5;
const SMALL_TEXT_SIZE: f32 = 11.;
const FOOTER_HEIGHT: f32 = 40.;
const KEY_RADIUS: f32 = 5.;

fn opacity(reveal: &Reveal) -> f32 {
    reveal.opacity.value().clamp(0., 1.)
}

fn key(label: &'static str, colors: &ui::Colors) -> impl IntoElement {
    div()
        .px(px(5.))
        .rounded(px(KEY_RADIUS))
        .bg(colors.pill)
        .border_1()
        .border_color(colors.tile_border)
        .child(label)
}

pub fn render(rig: &Rig, selected: usize, cx: &Context<Companion>) -> impl IntoElement {
    let theme = *cx.theme();
    let colors = theme.colors;
    let [width, height] = rig.geometry.panel;

    let header = div()
        .opacity(opacity(&rig.header))
        .absolute()
        .top(px(rig.header.offset.value()))
        .left(px(HEADER_INSET.0))
        .right(px(HEADER_INSET.1))
        .h(theme.metrics.panel_header)
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(TITLE_SIZE))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(colors.text)
        .child("Clips")
        .child(
            div()
                .px(px(7.))
                .rounded_full()
                .bg(colors.pill)
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(colors.pill_text)
                .child(SAMPLE_CLIPS.len().to_string()),
        );

    let rows = SAMPLE_CLIPS
        .iter()
        .zip(&rig.rows)
        .enumerate()
        .map(|(i, (clip, reveal))| {
            let (glyph, kind, swatch): (&str, &str, Option<Hsla>) = match clip.kind {
                Kind::Text => ("Aa", "Text", None),
                Kind::Link => ("↗", "Link", None),
                Kind::Color(hex) => ("", "Color", Some(rgb(hex).into())),
            };
            div()
                .id(("clip", i))
                .opacity(opacity(reveal))
                .absolute()
                .left_0()
                .right_0()
                .top(px(i as f32 * ROW_PITCH + reveal.offset.value()))
                .h(px(ROW_HEIGHT))
                .px_2()
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(theme.metrics.row_radius)
                .when(i == selected, |row| row.bg(colors.row_selected))
                .hover(|row| row.bg(colors.row_hover))
                .child(
                    div()
                        .size(px(TILE))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(TILE_RADIUS))
                        .bg(swatch.unwrap_or(colors.tile))
                        .border_1()
                        .border_color(colors.tile_border)
                        .text_size(px(SMALL_TEXT_SIZE))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(glyph),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(ROW_TEXT_SIZE))
                                .text_color(colors.text)
                                .truncate()
                                .child(clip.text),
                        )
                        .child(
                            div()
                                .text_size(px(SMALL_TEXT_SIZE))
                                .text_color(colors.text_muted)
                                .child(kind),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.paste(i, cx)))
        });

    let footer = div()
        .opacity(opacity(&rig.footer))
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(-rig.footer.offset.value()))
        .h(px(FOOTER_HEIGHT))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(14.))
        .border_t_1()
        .border_color(colors.divider)
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(colors.text_faint)
        .child(div().flex().gap_1().child(key("↵", &colors)).child("Paste"))
        .child(
            div()
                .flex()
                .gap_1()
                .child(key("Esc", &colors))
                .child("Close"),
        );

    div()
        .absolute()
        .right(px(BORDER))
        .bottom(px(BORDER))
        .w(px(width - 2. * BORDER))
        .h(px(height - 2. * BORDER))
        .child(header)
        .child(
            div()
                .absolute()
                .top(px(LIST_TOP))
                .left(px(LIST_INSET))
                .right(px(LIST_INSET))
                .bottom(px(FOOTER_HEIGHT))
                .children(rows),
        )
        .child(footer)
}
