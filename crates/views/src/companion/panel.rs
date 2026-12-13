//! The open panel's content: header, clip rows and key hints, each fading in on its own spring.

use std::sync::Arc;

use gpui::{
    Bounds, Context, Div, Entity, Hsla, Image, ImageFormat, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels, Point, ScrollEvent,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, px, rgb,
};
use state::{Clip, Kind};
use ui::{ActiveTheme, IconName, TextInput, icon};

use super::Companion;
use super::layout::{Layout, SECTION_PITCH};
use super::rig::{Reveal, Rig};

// Content sits inside the body's 1 px border.
pub const BORDER: f32 = 1.;
const HEADER_INSET: (f32, f32) = (16., 72.);
const TITLE_SIZE: f32 = 14.;
const COG: f32 = 26.;
const COG_OUTSET: f32 = -6.;
const COG_ICON: f32 = 15.;
const SEARCH_TOP: f32 = 52.;
const SEARCH_HEIGHT: f32 = 36.;
const SEARCH_INSET: f32 = 10.;
const SEARCH_RADIUS: f32 = 10.;
const SEARCH_ICON: f32 = 14.;
pub const LIST_TOP: f32 = 96.;
pub const LIST_INSET: f32 = 6.;
pub const ROW_PITCH: f32 = 50.;
/// The rows that fit between the header and the footer: each one has its own reveal, the
/// rows further down share the last one.
pub const ANIMATED_ROWS: usize = 6;
pub const ROW_HEIGHT: f32 = 46.;
const TILE: f32 = 30.;
const TILE_RADIUS: f32 = 8.;
const TILE_ICON: f32 = 14.;
const FAVICON: f32 = 16.;
const STAR_ICON: f32 = 12.;
const ROW_TEXT_SIZE: f32 = 12.5;
const SMALL_TEXT_SIZE: f32 = 11.;
const FOOTER_HEIGHT: f32 = 40.;
const KEY_RADIUS: f32 = 5.;
const EMPTY_INSET: f32 = 10.;
/// Pixels per wheel line.
const SCROLL_LINE: f32 = 20.;
const SCROLLBAR_WIDTH: f32 = 3.;
const SCROLLBAR_INSET: f32 = 2.;
const THUMB_MIN: f32 = 24.;
/// The scrollbar's clickable width, wider than what it draws.
const SCROLLBAR_GRIP: f32 = 12.;
/// How tall the list's edges fade where more clips lie beyond.
const EDGE_FADE: f32 = 32.;
// Gradient angles, as in CSS.
const TOWARDS_TOP: f32 = 0.;
const TOWARDS_BOTTOM: f32 = 180.;

/// The clip list's visible height in a panel this tall.
pub fn list_height(panel_height: f32) -> f32 {
    panel_height - 2. * BORDER - LIST_TOP - FOOTER_HEIGHT
}

/// How far a list `content` tall scrolls down in a panel this tall.
pub fn max_scroll(panel_height: f32, content: f32) -> f32 {
    (content - list_height(panel_height)).max(0.)
}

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

/// How long ago, in a few characters: "Just now", "5 min", "3 h", "Yesterday", "4 d".
fn ago(copied_at: i64, now: i64) -> String {
    const MINUTE: i64 = 60_000;
    let minutes = (now - copied_at).max(0) / MINUTE;
    match minutes {
        0 => "Just now".into(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        1440..2880 => "Yesterday".into(),
        _ => format!("{} d", minutes / 1440),
    }
}

/// The clip's first line with text in it.
pub fn title(content: &str) -> String {
    content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// What the panel shows, besides the rig's springs.
pub struct Content<'a> {
    pub clips: &'a [Clip],
    pub layout: &'a Layout,
    /// Every clip in the history.
    pub count: usize,
    pub selected: usize,
    pub query: &'a str,
    pub search: &'a Entity<TextInput>,
    /// Unix time, in milliseconds.
    pub now: i64,
}

pub fn render(rig: &Rig, content: Content, cx: &Context<Companion>) -> impl IntoElement {
    let Content {
        clips,
        layout,
        count,
        selected,
        query,
        search,
        now,
    } = content;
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
                .child(count.to_string()),
        );

    let list_height = list_height(height);
    let scroll = rig.scroll.value();
    let rows = clips
        .iter()
        .enumerate()
        .filter_map(|(i, clip)| {
            let reveal = &rig.rows[i.min(ANIMATED_ROWS - 1)];
            let top = layout.rows[i] + reveal.offset.value() - scroll;
            (top < list_height && top + ROW_HEIGHT > 0.).then_some((i, clip, reveal, top))
        })
        .map(|(i, clip, reveal, top)| {
            let (glyph, swatch): (Option<IconName>, Option<Hsla>) = match clip.kind {
                Kind::Text => (Some(IconName::FontCase), None),
                Kind::Link if clip.favicon.is_some() => (None, None),
                Kind::Link => (Some(IconName::Link), None),
                Kind::Code => (Some(IconName::CurlyBrackets), None),
                Kind::Color => (None, Kind::color(&clip.content).map(|hex| rgb(hex).into())),
                Kind::Image => (None, None),
            };
            let thumbnail = clip.image.as_ref().map(|image| {
                img(Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    image.thumbnail.to_vec(),
                )))
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(px(TILE_RADIUS - BORDER))
            });
            let favicon = clip.favicon.as_ref().map(|png| {
                img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                    .size(px(FAVICON))
                    .object_fit(ObjectFit::Contain)
            });
            let details = [
                clip.image
                    .as_ref()
                    .map(|image| format!("{} × {}", image.width, image.height)),
                clip.source_app.clone(),
                Some(ago(clip.copied_at, now)),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let name = match clip.kind {
                Kind::Image => "Image".to_owned(),
                _ => title(&clip.content),
            };
            div()
                .id(("clip", i))
                .opacity(opacity(reveal))
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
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
                        .text_color(colors.text)
                        .overflow_hidden()
                        .children(glyph.map(|name| icon(name, colors.text).size(px(TILE_ICON))))
                        .children(thumbnail)
                        .children(favicon),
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
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(px(SMALL_TEXT_SIZE))
                                .text_color(colors.text_muted)
                                .truncate()
                                .child(details),
                        ),
                )
                .when(clip.favorite, |row| {
                    row.child(
                        icon(IconName::StarFill, colors.text)
                            .flex_none()
                            .size(px(STAR_ICON)),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| this.paste(i, cx)))
        });

    // Each header moves and fades with the row it heads.
    let sections = layout.sections.iter().filter_map(|section| {
        let reveal = &rig.rows[section.first.min(ANIMATED_ROWS - 1)];
        let top = section.top + reveal.offset.value() - scroll;
        (top < list_height && top + SECTION_PITCH > 0.).then(|| {
            div()
                .opacity(opacity(reveal))
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .h(px(SECTION_PITCH))
                .px_2()
                .flex()
                .items_center()
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(colors.text_faint)
                .child(section.period.label())
        })
    });

    let search = div()
        .opacity(opacity(&rig.search))
        .absolute()
        .top(px(SEARCH_TOP + rig.search.offset.value()))
        .left(px(SEARCH_INSET))
        .right(px(SEARCH_INSET))
        .h(px(SEARCH_HEIGHT))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(SEARCH_RADIUS))
        .bg(colors.search)
        .border_1()
        .border_color(colors.search_border)
        .text_size(px(ROW_TEXT_SIZE))
        .child(
            icon(IconName::Magnifier, colors.text_faint)
                .flex_none()
                .size(px(SEARCH_ICON)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(colors.text)
                .child(search.clone()),
        )
        .when(!query.is_empty(), |search| {
            search.child(
                div()
                    .flex_none()
                    .flex()
                    .gap_1()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_faint)
                    .child(key("Esc", &colors))
                    .child("Clear"),
            )
        });

    let empty = if query.is_empty() {
        "Copy something: it shows up here.".to_owned()
    } else {
        format!("No clip contains “{query}”.")
    };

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
                .child(key("Ctrl D", &colors))
                .child("Favorite"),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .child(key("Esc", &colors))
                .child("Close"),
        )
        .child(
            div()
                .id("settings")
                .ml_auto()
                // The icon lines up with the footer's inset, not its hover square.
                .mr(px(COG_OUTSET))
                .flex()
                .items_center()
                .justify_center()
                .size(px(COG))
                .rounded(theme.metrics.control_radius)
                .cursor_pointer()
                .text_color(colors.text_muted)
                .hover(|cog| cog.bg(colors.row_hover).text_color(colors.text))
                .on_click(|_, _, cx| crate::settings::open(cx))
                .child(icon(IconName::Gear, colors.text_muted).size(px(COG_ICON))),
        );

    div()
        .absolute()
        .right(px(BORDER))
        .bottom(px(BORDER))
        .w(px(width - 2. * BORDER))
        .h(px(height - 2. * BORDER))
        .child(header)
        .child(search)
        .child(
            div()
                .absolute()
                .top(px(LIST_TOP))
                .left(px(LIST_INSET))
                .right(px(LIST_INSET))
                .bottom(px(FOOTER_HEIGHT))
                .id("clips")
                .overflow_hidden()
                .on_scroll(cx.listener(scroll_list))
                .children(sections)
                .children(rows)
                .children(edge_fades(rig, layout.height(), height, &colors))
                .when(clips.is_empty(), |list| {
                    list.child(
                        div()
                            .p(px(EMPTY_INSET))
                            .text_size(px(ROW_TEXT_SIZE))
                            .text_color(colors.text_muted)
                            .child(empty),
                    )
                }),
        )
        .children(scrollbar(rig, layout.height(), height, &colors, cx))
        .child(footer)
}

fn scroll_list(
    this: &mut Companion,
    event: &ScrollEvent,
    _: &mut Window,
    cx: &mut Context<Companion>,
) {
    let delta = event.delta.pixel_delta(px(SCROLL_LINE));
    this.scroll_by(-f32::from(delta.y), cx);
}

/// The list's top and bottom fade into the body where clips are scrolled out of view, each
/// growing in with how far there is to scroll.
fn edge_fades(rig: &Rig, content: f32, panel_height: f32, colors: &ui::Colors) -> [Div; 2] {
    let scroll = rig.scroll.value();
    let beyond = [scroll, max_scroll(panel_height, content) - scroll];
    let clear = Hsla {
        a: 0.,
        ..colors.body
    };
    let fade = |strength: f32, angle: f32| {
        div()
            .opacity((strength / EDGE_FADE).clamp(0., 1.))
            .absolute()
            .left_0()
            .right_0()
            .h(px(EDGE_FADE))
            .bg(linear_gradient(
                angle,
                linear_color_stop(colors.body, 0.),
                linear_color_stop(clear, 1.),
            ))
    };
    [
        fade(beyond[0], TOWARDS_BOTTOM).top_0(),
        fade(beyond[1], TOWARDS_TOP).bottom_0(),
    ]
}

/// Whether `p` is over the scrollbar's grip, in a body with these bounds.
pub fn over_scrollbar(body: Bounds<Pixels>, p: Point<Pixels>) -> bool {
    let (x, y) = (f32::from(p.x), f32::from(p.y));
    let right = f32::from(body.right()) - BORDER;
    let top = f32::from(body.top()) + BORDER + LIST_TOP;
    let bottom = f32::from(body.bottom()) - BORDER - FOOTER_HEIGHT;
    (right - LIST_INSET - SCROLLBAR_GRIP..=right).contains(&x) && (top..=bottom).contains(&y)
}

/// Where the scrollbar's thumb sits along the list, in pixels from its top: (top, length).
pub fn thumb(panel_height: f32, content: f32, scroll: f32) -> Option<(f32, f32)> {
    let max = max_scroll(panel_height, content);
    if max <= 0. {
        return None;
    }
    let track = list_height(panel_height) - 2. * SCROLLBAR_INSET;
    let length = (track * track / (track + max)).max(THUMB_MIN);
    let at = (scroll / max).clamp(0., 1.);
    Some((SCROLLBAR_INSET + at * (track - length), length))
}

/// How many pixels of scroll one pixel of thumb travel is worth.
pub fn scroll_per_thumb_pixel(panel_height: f32, content: f32) -> f32 {
    let max = max_scroll(panel_height, content);
    match thumb(panel_height, content, 0.) {
        Some((_, length)) => max / (list_height(panel_height) - 2. * SCROLLBAR_INSET - length),
        None => 0.,
    }
}

/// A thin thumb along the list's right edge, when the clips don't all fit. Its grip reaches
/// the panel's edge, and keeps the rows underneath from taking the click.
fn scrollbar(
    rig: &Rig,
    content: f32,
    panel_height: f32,
    colors: &ui::Colors,
    cx: &Context<Companion>,
) -> Option<impl IntoElement> {
    let (top, length) = thumb(panel_height, content, rig.scroll.value())?;
    Some(
        div()
            .id("scrollbar")
            .opacity(opacity(&rig.footer) * rig.scrollbar.value().clamp(0., 1.))
            .absolute()
            .top(px(LIST_TOP))
            .bottom(px(FOOTER_HEIGHT))
            .right_0()
            .w(px(LIST_INSET + SCROLLBAR_GRIP))
            .occlude()
            .on_scroll(cx.listener(scroll_list))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.grab_scrollbar(f32::from(event.position.y), cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .right(px(LIST_INSET))
                    .top(px(top))
                    .w(px(SCROLLBAR_WIDTH))
                    .h(px(length))
                    .rounded_full()
                    .bg(colors.scrollbar),
            ),
    )
}
