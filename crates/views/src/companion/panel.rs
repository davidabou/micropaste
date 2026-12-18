//! The open panel's content: header, clip rows and footer, each fading in on its own spring.

use std::path::Path;
use std::sync::Arc;

use gpui::{
    AnyElement, AppContext, Bounds, Context, Div, DragMoveEvent, ElementId, Entity, ExternalPaths,
    Hsla, Image, ImageFormat, Img, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ObjectFit, ParentElement, PathBuilder, Pixels, Point, Render, ScrollEvent, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage, Window, canvas, div,
    img, linear_color_stop, linear_gradient, point, prelude::FluentBuilder, px, rgba,
};
use state::{Clip, ClipId, Collection, CollectionId, Kind, Tab, Wrapped};
use ui::{ActiveTheme, IconName, TextInput, icon};

use super::Companion;
use super::details::{self, Details};
use super::layout::{Layout, SECTION_PITCH};
use super::menu::{self, Menu, Target};
use super::rig::{ClosedTab, Reveal, Rig};
use super::wrapped::{self, Show};

// Content sits inside the body's 1 px border.
pub const BORDER: f32 = 1.;
pub const HEADER_INSET: (f32, f32) = (16., 72.);
pub const TITLE_SIZE: f32 = 14.;
const COUNT_PADDING: f32 = 7.;
pub const COG: f32 = 26.;
pub const COG_ICON: f32 = 15.;
const SEARCH_TOP: f32 = 52.;
const SEARCH_HEIGHT: f32 = 36.;
const SEARCH_INSET: f32 = 10.;
const SEARCH_RADIUS: f32 = 10.;
const SEARCH_PADDING: f32 = 10.;
const SEARCH_GAP: f32 = 8.;
const SEARCH_ICON: f32 = 14.;
// The app the list is narrowed to, as a pill in the search field.
const SOURCE_PILL_HEIGHT: f32 = 22.;
const SOURCE_PILL_PADDING: f32 = 8.;
const SOURCE_PILL_GAP: f32 = 5.;
const SOURCE_PILL_MAX_WIDTH: f32 = 140.;
const SOURCE_PILL_ICON: f32 = 12.;
const CLEAR_ICON: f32 = 10.;
const CHIPS_TOP: f32 = SEARCH_TOP + SEARCH_HEIGHT + 8.;
const CHIP_HEIGHT: f32 = 26.;
const CHIP_PADDING: f32 = 11.;
const CHIP_GAP: f32 = 6.;
const CHIP_TEXT_SIZE: f32 = 11.5;
const PLUS_ICON: f32 = 12.;
// The dashed outline of the tabs a dragged clip can go to.
const OUTLINE_WIDTH: f32 = 1.;
const OUTLINE_DASH: f32 = 3.;
const OUTLINE_GAP: f32 = 2.5;
/// Room around the tabs for one to swell into, past the scroller's clip.
const SWELL_ROOM: f32 = 4.;
/// Room above the tabs for the "+1" to rise into.
const PLUS_ONE_ROOM: f32 = 28.;
/// Where the "+1" starts, from its tab's top: it rises from there.
const PLUS_ONE_TOP: f32 = -8.;
const PLUS_ONE_TEXT_SIZE: f32 = 12.;
const NAMING_WIDTH: f32 = 120.;
/// How much the + widens into the field for a new collection's name, narrowing the tabs.
pub const NAMING_GROWTH: f32 = NAMING_WIDTH - CHIP_HEIGHT;
const DRAGGED_MAX_WIDTH: f32 = 200.;
/// The dragged clip's pill sits this far below and right of the cursor.
const DRAGGED_NUDGE: f32 = 10.;
pub const LIST_TOP: f32 = CHIPS_TOP + CHIP_HEIGHT + 6.;
pub const LIST_INSET: f32 = 6.;
pub const ROW_PITCH: f32 = 50.;
/// The rows that fit between the header and the footer: each one has its own reveal, the
/// rows further down share the last one.
pub const ANIMATED_ROWS: usize = 6;
pub const ROW_HEIGHT: f32 = 46.;
pub const TILE: f32 = 30.;
pub const TILE_RADIUS: f32 = 8.;
const TILE_ICON: f32 = 14.;
const FAVICON: f32 = 16.;
/// The source app's icon, before its name under the clip.
const APP_ICON: f32 = 12.;
const DETAILS_GAP: f32 = 4.;
const STAR_ICON: f32 = 12.;
/// A favorite's star, on its tile's corner, past the tile by this much.
const BADGE: f32 = 14.;
const BADGE_ICON: f32 = 9.;
const BADGE_OVERHANG: f32 = 4.;
pub const ROW_PADDING: f32 = 8.;
const ROW_GAP: f32 = 10.;
const ROW_BUTTON: f32 = 26.;
const ROW_BUTTON_ICON: f32 = 14.;
/// The trash is as far from the row's end as from its top and bottom.
const ROW_BUTTON_INSET: f32 = (ROW_HEIGHT - ROW_BUTTON) / 2.;
/// How wide the text fades out before a hovered row's trash.
const BUTTONS_FADE: f32 = 24.;
/// How far right the trash comes in from.
const TRASH_SLIDE: f32 = 6.;
// Hover groups: the trash shows over its row, and turns red over itself.
const CLIP_ROW: &str = "clip-row";
const REMOVE_BUTTON: &str = "remove-clip";
pub const ROW_TEXT_SIZE: f32 = 12.5;
pub const SMALL_TEXT_SIZE: f32 = 11.;
pub const FOOTER_HEIGHT: f32 = 40.;
const KEY_RADIUS: f32 = 5.;
const KEY_PADDING: f32 = 5.;
const EMPTY_INSET: f32 = 10.;
// An empty list: an icon on a tile over a line of text, in the middle.
const EMPTY_TILE: f32 = 44.;
const EMPTY_TILE_RADIUS: f32 = 12.;
const EMPTY_ICON: f32 = 20.;
const EMPTY_GAP: f32 = 12.;
const EMPTY_TEXT_WIDTH: f32 = 220.;
/// The place a dragged clip leaves, and goes to, in its collection.
const SORTED_OPACITY: f32 = 0.35;
/// How far in from each side a clip taken out crumples.
const LEAVE_INSET: f32 = 36.;
/// Pixels per wheel line.
const SCROLL_LINE: f32 = 20.;
const SCROLLBAR_WIDTH: f32 = 3.;
const SCROLLBAR_INSET: f32 = 2.;
const THUMB_MIN: f32 = 24.;
/// The scrollbar's clickable width, wider than what it draws.
const SCROLLBAR_GRIP: f32 = 12.;
/// How tall the list's edges fade where more clips lie beyond.
const EDGE_FADE: f32 = 32.;
/// How wide the tabs' ends fade where more tabs lie beyond.
const TABS_FADE: f32 = 24.;
// Gradient angles, as in CSS.
const TOWARDS_TOP: f32 = 0.;
const TOWARDS_RIGHT: f32 = 90.;
const TOWARDS_BOTTOM: f32 = 180.;
const TOWARDS_LEFT: f32 = 270.;

/// The clip list's visible height in a panel this tall.
pub fn list_height(panel_height: f32) -> f32 {
    panel_height - 2. * BORDER - LIST_TOP - FOOTER_HEIGHT
}

/// How far a list `content` tall scrolls down in a panel this tall.
pub fn max_scroll(panel_height: f32, content: f32) -> f32 {
    list_scroll(panel_height, content).max()
}

/// Where a list `content` tall scrolls in a panel this tall.
pub fn list_scroll(panel_height: f32, content: f32) -> Scroll {
    Scroll {
        top: LIST_TOP,
        view: list_height(panel_height),
        content,
        right: 0.,
    }
}

/// A view scrolled in the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scrolled {
    List,
    Details,
    /// The text in the details' preview box.
    Text,
}

/// Where a view scrolls: its top in the panel's content, how tall it shows, and how tall its
/// content is.
#[derive(Clone, Copy, Debug)]
pub struct Scroll {
    pub top: f32,
    pub view: f32,
    pub content: f32,
    /// How far its right edge is from the panel content's.
    pub right: f32,
}

impl Scroll {
    /// How far it scrolls down.
    pub fn max(self) -> f32 {
        (self.content - self.view).max(0.)
    }

    /// Where the scrollbar's thumb sits along the view, in pixels from its top: (top, length).
    pub fn thumb(self, scroll: f32) -> Option<(f32, f32)> {
        let max = self.max();
        if max <= 0. {
            return None;
        }
        let track = self.view - 2. * SCROLLBAR_INSET;
        let length = (track * track / (track + max)).max(THUMB_MIN);
        let at = (scroll / max).clamp(0., 1.);
        Some((SCROLLBAR_INSET + at * (track - length), length))
    }

    /// How many pixels of scroll one pixel of thumb travel is worth.
    pub fn per_thumb_pixel(self) -> f32 {
        match self.thumb(0.) {
            Some((_, length)) => self.max() / (self.view - 2. * SCROLLBAR_INSET - length),
            None => 0.,
        }
    }
}

fn opacity(reveal: &Reveal) -> f32 {
    reveal.opacity.value().clamp(0., 1.)
}

fn key(label: &'static str, colors: &ui::Colors) -> impl IntoElement {
    div()
        .px(px(KEY_PADDING))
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

/// The clip's first line with text in it, followed by "…" when other lines with text follow.
pub fn title(content: &str) -> String {
    let mut lines = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    if lines.next().is_some() {
        format!("{first}…")
    } else {
        first.to_owned()
    }
}

/// A collection's name being typed, in place of its tab or after the tabs for a new one.
#[derive(Clone, Copy)]
pub struct Naming<'a> {
    pub input: &'a Entity<TextInput>,
    pub renaming: Option<CollectionId>,
}

/// What the panel shows, besides the rig's springs.
pub struct Content<'a> {
    pub tab: Tab,
    pub collections: &'a [Collection],
    pub tabs_scroll: &'a ScrollHandle,
    pub naming: Option<Naming<'a>>,
    /// The open menu, and the one closed still on its way out.
    pub menus: [Option<&'a Menu>; 2],
    /// A clip's details, over the list.
    pub details: Option<&'a Details>,
    /// The year in review, over it all.
    pub wrapped: Option<&'a Show>,
    pub clips: &'a [Clip],
    pub layout: &'a Layout,
    /// Every clip in the history.
    pub count: usize,
    /// The row the arrow keys are on, while they are in use.
    pub selected: Option<usize>,
    /// The row being dragged to another place in its collection.
    pub sorted: Option<usize>,
    pub query: &'a str,
    /// The app the clips are narrowed to.
    pub source: Option<&'a str>,
    pub source_icon: Option<Arc<[u8]>>,
    pub search: &'a Entity<TextInput>,
    /// Unix time, in milliseconds.
    pub now: i64,
}

pub fn render(rig: &Rig, content: Content, cx: &Context<Companion>) -> impl IntoElement {
    let Content {
        tab,
        collections,
        tabs_scroll,
        naming,
        menus,
        details,
        wrapped,
        clips,
        layout,
        count,
        selected,
        sorted,
        query,
        source,
        source_icon,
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
                .px(px(COUNT_PADDING))
                .rounded_full()
                .bg(colors.pill)
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(colors.pill_text)
                .child(count.to_string()),
        );

    let list_height = list_height(height);
    let scroll = rig.scroll.value();
    // There every clip is a favorite, and the trash takes it out of the Favorites.
    let in_favorites = tab == Tab::Collection(CollectionId::FAVORITES);
    let rows = clips
        .iter()
        .enumerate()
        .filter_map(|(i, clip)| {
            let reveal = &rig.rows[i.min(ANIMATED_ROWS - 1)];
            let top = row_top(rig, layout, i);
            (top < list_height && top + ROW_HEIGHT > 0.).then_some((i, clip, reveal, top))
        })
        .map(|(i, clip, reveal, top)| {
            let id = clip.id;
            let dragged = DraggedClip {
                id,
                name: name(clip).into(),
                grab: Point::default(),
            };
            let filter = source.is_none().then_some((i, cx));
            row(clip, now, !in_favorites, true, &theme, filter)
                .child(remove_button(i, id, rig.hover.shown(id), &theme, cx))
                .group(CLIP_ROW)
                .id(("clip", i))
                .on_hover(cx.listener(move |this, hovered: &bool, _, _| {
                    if *hovered {
                        this.hover_row(i);
                        this.rig.hover.enter(id);
                    } else {
                        this.rig.hover.leave(id);
                    }
                }))
                .on_drag(dragged, |dragged, grab, _, cx| {
                    cx.new(|_| DraggedClip {
                        grab,
                        ..dragged.clone()
                    })
                })
                .opacity(if sorted == Some(i) {
                    opacity(reveal) * SORTED_OPACITY
                } else {
                    opacity(reveal)
                })
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .when(selected == Some(i), |row| row.bg(colors.row_selected))
                .hover(|row| row.bg(colors.row_hover))
                .on_click(cx.listener(move |this, _, _, cx| this.paste(i, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(Target::Clip(id), event.position, cx)
                    }),
                )
        });

    // A clip taken out crumples where it was, under the rows closing the gap.
    let leaving = rig.leaving.clip.as_ref().map(|(clip, top)| {
        let leaving = &rig.leaving;
        let inset = leaving.squeeze.value() * LEAVE_INSET;
        row(clip, now, !in_favorites, true, &theme, None)
            .opacity(leaving.opacity.value().clamp(0., 1.))
            .absolute()
            .left(px(inset))
            .right(px(inset))
            .top(px(top - scroll + leaving.drop.value()))
            .overflow_hidden()
            .bg(colors.row_selected)
    });

    // Each header moves and fades with the row it heads.
    let sections = layout.sections.iter().filter_map(|section| {
        let reveal = &rig.rows[section.first.min(ANIMATED_ROWS - 1)];
        let offset = if rig.held_header == Some(section.first) {
            0.
        } else {
            reveal.offset.value()
        };
        let top = section.top + offset - scroll;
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
        .px(px(SEARCH_PADDING))
        .flex()
        .items_center()
        .gap(px(SEARCH_GAP))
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
        .when_some(source, |search, app| {
            // Its icon, from a clip it narrows the list to.
            search.child(source_pill(app, source_icon.clone(), &theme, cx))
        })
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

    let chips = chips(rig, tab, collections, tabs_scroll, naming, cx);

    let (empty_icon, empty) = if !query.is_empty() {
        let from = source.map(|app| format!(" from {app}")).unwrap_or_default();
        (
            IconName::Magnifier,
            format!("No clip{from} contains “{query}”."),
        )
    } else if let Some(app) = source {
        (IconName::Magnifier, format!("No clip from {app} here."))
    } else if tab == Tab::History {
        (
            IconName::Files,
            "Copy something: it shows up here.".to_owned(),
        )
    } else {
        let icon = if tab == Tab::Collection(CollectionId::FAVORITES) {
            IconName::Star
        } else {
            IconName::ArrowDownToSquare
        };
        (
            icon,
            "Drag a clip from History onto this tab to keep it here.".to_owned(),
        )
    };
    // Concentric with the panel's rounded corner, inside its border.
    let cog_inset = rig.geometry.panel_radius - BORDER - COG / 2.;
    let footer = div()
        .opacity(opacity(&rig.footer))
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(-rig.footer.offset.value()))
        .h(px(FOOTER_HEIGHT))
        .px(px(cog_inset))
        .pb(px(cog_inset))
        .flex()
        .items_end()
        .when(wrapped::in_season(), |footer| {
            footer.child(
                div()
                    .id("open-wrapped")
                    .h(px(COG))
                    .px(px(CHIP_PADDING))
                    .flex()
                    .items_center()
                    .gap(px(SOURCE_PILL_GAP))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(colors.chip)
                    .hover(|pill| pill.bg(colors.chip_hover))
                    .text_size(px(CHIP_TEXT_SIZE))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(colors.text_muted)
                    .on_click(cx.listener(|this, _, window, cx| this.open_wrapped(window, cx)))
                    .child(icon(IconName::StarFill, colors.text_muted).size(px(STAR_ICON)))
                    .child(format!("Your {} Wrapped", Wrapped::current_year())),
            )
        })
        .child(
            div()
                .id("settings")
                .ml_auto()
                .flex()
                .items_center()
                .justify_center()
                .size(px(COG))
                .rounded_full()
                .cursor_pointer()
                .hover(|cog| cog.bg(colors.chip_hover))
                .on_click(|_, _, cx| crate::settings::open(cx))
                .child(icon(IconName::Gear, colors.text_muted).size(px(COG_ICON))),
        );

    // The details grow out of their clip's row, or where it was if it is no longer shown.
    let details = details.map(|details| {
        let top = clips
            .iter()
            .position(|clip| clip.id == details.clip.id)
            .map_or(details.from, |i| row_top(rig, layout, i));
        let from = LIST_TOP + top.clamp(0., list_height - ROW_HEIGHT);
        let row = row(&details.clip, now, !in_favorites, false, &theme, None);
        (details, row, from)
    });
    let list_page = div()
        .absolute()
        .inset_0()
        .opacity(details::list_opacity(rig) * wrapped::list_opacity(rig))
        .child(header)
        .child(search)
        .child(chips)
        .child(
            div()
                .absolute()
                .top(px(LIST_TOP))
                .left(px(LIST_INSET + rig.tab_slide.value()))
                .right(px(LIST_INSET - rig.tab_slide.value()))
                .opacity(rig.tab_fade.value().clamp(0., 1.))
                .bottom(px(FOOTER_HEIGHT))
                .id("clips")
                .overflow_hidden()
                .on_drag_move(
                    cx.listener(|this, event: &DragMoveEvent<DraggedClip>, _, cx| {
                        let at = event.event.position;
                        let y = f32::from(at.y - event.bounds.top());
                        let clip = event.drag(cx).id;
                        this.sort_over(clip, y, event.bounds.contains(&at), cx);
                    }),
                )
                .on_drop(cx.listener(|this, _: &DraggedClip, _, cx| this.drop_sorted(cx)))
                .on_scroll(
                    cx.listener(|this, event, _, cx| scroll_wheel(this, Scrolled::List, event, cx)),
                )
                .children(sections)
                .children(leaving)
                .children(rows)
                .children(edge_fades(
                    [scroll, max_scroll(height, layout.height()) - scroll],
                    [&rig.rows[0], &rig.rows[ANIMATED_ROWS - 1]].map(opacity),
                    colors.body,
                ))
                .when(clips.is_empty(), |list| {
                    list.child(
                        div()
                            .absolute()
                            .inset_0()
                            .p(px(EMPTY_INSET))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(EMPTY_GAP))
                            .child(
                                div()
                                    .size(px(EMPTY_TILE))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(EMPTY_TILE_RADIUS))
                                    .bg(colors.tile)
                                    .border_1()
                                    .border_color(colors.tile_border)
                                    .child(
                                        icon(empty_icon, colors.text_muted).size(px(EMPTY_ICON)),
                                    ),
                            )
                            .child(
                                div()
                                    .max_w(px(EMPTY_TEXT_WIDTH))
                                    .text_center()
                                    .text_size(px(ROW_TEXT_SIZE))
                                    .text_color(colors.text_muted)
                                    .child(empty),
                            ),
                    )
                }),
        )
        .children(scrollbar(
            Scrolled::List,
            list_scroll(height, layout.height()),
            scroll,
            opacity(&rig.footer) * rig.scrollbar.value().clamp(0., 1.),
            cx,
        ))
        .child(footer);

    let size = [width - 2. * BORDER, height - 2. * BORDER];
    div()
        .absolute()
        .right(px(BORDER))
        .bottom(px(BORDER))
        .w(px(size[0]))
        .h(px(size[1]))
        // Kept while hidden: the search field in it keeps the focus.
        .child(list_page)
        .children(
            details.map(|(details, row, from)| details::render(details, rig, size, row, from, cx)),
        )
        .children(
            menus
                .into_iter()
                .flatten()
                .map(|menu| menu::render(menu, size, cx)),
        )
        .children(wrapped.map(|show| wrapped::render(show, rig, cx)))
}

/// Row `i`'s top in the list, as it comes in, is sorted and scrolled.
pub(super) fn row_top(rig: &Rig, layout: &Layout, i: usize) -> f32 {
    let reveal = &rig.rows[i.min(ANIMATED_ROWS - 1)];
    let sort = rig.sort.get(i).map_or(0., |spring| spring.value());
    layout.rows[i] + reveal.offset.value() + sort - rig.scroll.value()
}

/// A clip's name in the list: its first line, or what it is.
pub(super) fn name(clip: &Clip) -> String {
    match clip.kind {
        Kind::Image => "Image".to_owned(),
        Kind::Files => {
            let mut paths = Kind::paths(&clip.content);
            let first = paths.next().map(file_name).unwrap_or_default();
            match paths.count() {
                0 => first,
                more => format!("{first} and {more} more"),
            }
        }
        _ => title(&clip.content),
    }
}

/// The last part of a path: a file's name, a folder's, or a drive's.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// `tile` filled with `color`, over checkers where it is see-through. `radius` is the tile's
/// inside corner, and the checkers' squares as wide.
pub fn swatch(tile: Div, color: Hsla, radius: f32, colors: &ui::Colors) -> Div {
    if color.a >= 1. {
        return tile.bg(color);
    }
    tile.relative()
        .child(ui::checkers(radius, radius, colors.checker))
        .child(div().absolute().size_full().rounded(px(radius)).bg(color))
}

/// What a clip's tile shows when it is neither an image nor a color: a glyph, its site's icon,
/// or its preview: the image among its files, its SVG code drawn.
pub(super) fn tile_glyph(clip: &Clip, colors: &ui::Colors) -> Option<AnyElement> {
    if let Some(png) = &clip.preview {
        return Some(
            thumbnail(png, TILE_RADIUS - BORDER)
                .size_full()
                .into_any_element(),
        );
    }
    let glyph = match clip.kind {
        Kind::Text => IconName::FontCase,
        Kind::Link => match &clip.favicon {
            Some(png) => {
                return Some(
                    img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                        .size(px(FAVICON))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element(),
                );
            }
            None => IconName::Link,
        },
        Kind::Code => IconName::CurlyBrackets,
        Kind::Files if clip.content.contains('\n') => IconName::Files,
        Kind::Files => IconName::File,
        Kind::Color | Kind::Image => return None,
    };
    Some(
        icon(glyph, colors.text)
            .size(px(TILE_ICON))
            .into_any_element(),
    )
}

/// A thumbnail covering its tile, whose inside corners are this round.
pub(super) fn thumbnail(png: &[u8], radius: f32) -> Img {
    img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
        .object_fit(ObjectFit::Cover)
        .rounded(px(radius))
}

/// A clip's row, laid out, without its place in the list nor what it does. With `star`, a
/// favorite's tile wears one in its corner. With `filter`, row `i` of the list, a click on its
/// source app shows only the clips from there. Without `tile`, its tile's place is left empty.
fn row(
    clip: &Clip,
    now: i64,
    star: bool,
    tile: bool,
    theme: &ui::Theme,
    filter: Option<(usize, &Context<Companion>)>,
) -> Div {
    let colors = theme.colors;
    let swatch: Option<Hsla> = Kind::color(&clip.content)
        .filter(|_| clip.kind == Kind::Color)
        .map(|hex| rgba(hex).into());
    let thumbnail = clip
        .image
        .as_ref()
        .map(|image| thumbnail(&image.thumbnail, TILE_RADIUS - BORDER).size_full());
    let app_icon = clip.app_icon.as_ref().map(|png| {
        img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
            .flex_none()
            .size(px(APP_ICON))
            .object_fit(ObjectFit::Contain)
    });
    // The source app, with its icon, and when it was copied.
    let source = clip.source_app.as_ref().map(|app| {
        let source = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(DETAILS_GAP))
            .children(app_icon)
            .child(div().min_w_0().truncate().child(app.clone()));
        let Some((i, cx)) = filter else {
            return source.into_any_element();
        };
        let app = app.clone();
        source
            .id(("source", i))
            .cursor_pointer()
            .hover(|source| source.text_color(colors.text).underline())
            // Neither a paste nor a drag starts from the row under it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.filter_by_source(app.clone(), cx);
            }))
            .into_any_element()
    });
    let copied = div()
        .flex_none()
        .child(ago(clip.copied_at, now))
        .into_any_element();
    let details = source
        .into_iter()
        .chain([copied])
        .enumerate()
        .flat_map(|(i, detail)| {
            (i > 0)
                .then(|| div().flex_none().child("·").into_any_element())
                .into_iter()
                .chain([detail])
        });
    div()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .rounded(theme.metrics.row_radius)
        .child(
            div()
                .relative()
                .flex_none()
                .size(px(TILE))
                .when(tile, |slot| {
                    slot.child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(TILE_RADIUS))
                            .bg(colors.tile)
                            .when_some(swatch, |tile, color| {
                                self::swatch(tile, color, TILE_RADIUS - BORDER, &colors)
                            })
                            .border_1()
                            .border_color(colors.tile_border)
                            .text_color(colors.text)
                            .overflow_hidden()
                            .children(tile_glyph(clip, &colors))
                            .children(thumbnail),
                    )
                })
                .when(star && clip.favorite, |tile| {
                    tile.child(
                        div()
                            .absolute()
                            .top(px(-BADGE_OVERHANG))
                            .right(px(-BADGE_OVERHANG))
                            .size(px(BADGE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::StarFill, colors.text).size(px(BADGE_ICON))),
                    )
                }),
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
                        .child(name(clip)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(DETAILS_GAP))
                        .text_size(px(SMALL_TEXT_SIZE))
                        .text_color(colors.text_muted)
                        .whitespace_nowrap()
                        .children(details),
                ),
        )
}

/// The app the list is narrowed to, with its icon, and a cross to show every app again.
fn source_pill(
    app: &str,
    app_icon: Option<Arc<[u8]>>,
    theme: &ui::Theme,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let colors = theme.colors;
    div()
        .flex_none()
        .max_w(px(SOURCE_PILL_MAX_WIDTH))
        .h(px(SOURCE_PILL_HEIGHT))
        .pl(px(SOURCE_PILL_PADDING))
        .flex()
        .items_center()
        .gap(px(SOURCE_PILL_GAP))
        .rounded_full()
        .bg(colors.chip_active)
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(colors.text)
        .children(app_icon.map(|png| {
            img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                .flex_none()
                .size(px(SOURCE_PILL_ICON))
                .object_fit(ObjectFit::Contain)
        }))
        .child(div().min_w_0().truncate().child(app.to_owned()))
        .child(
            div()
                .id("clear-source")
                .flex_none()
                .size(px(SOURCE_PILL_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|clear| clear.bg(colors.chip_hover))
                .on_click(cx.listener(|this, _, _, cx| this.clear_source(cx)))
                .child(icon(IconName::Xmark, colors.text_muted).size(px(CLEAR_ICON))),
        )
}

/// The trash over a hovered row's right end: the text fades out under it, so it takes no room
/// from it. It takes the clip out of the tab shown. It comes in from the right, fading in, as
/// `shown` goes from 0 to 1.
fn remove_button(
    i: usize,
    id: ClipId,
    shown: f32,
    theme: &ui::Theme,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let colors = theme.colors;
    let behind = colors.body.blend(colors.row_hover);
    let button = div()
        .id(("remove", i))
        .relative()
        .left(px((1. - shown) * TRASH_SLIDE))
        .flex_none()
        .size(px(ROW_BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .group(REMOVE_BUTTON)
        // Neither a paste nor a drag starts from the row under it.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .hover(|button| button.bg(colors.danger_background))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.remove_clip(id, cx);
        }))
        .child(
            icon(IconName::TrashBin, colors.text_muted)
                .size(px(ROW_BUTTON_ICON))
                .group_hover(REMOVE_BUTTON, |trash| trash.text_color(colors.danger)),
        );
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .flex()
        .opacity(shown)
        .child(div().w(px(BUTTONS_FADE)).h_full().bg(linear_gradient(
            TOWARDS_RIGHT,
            linear_color_stop(behind.alpha(0.), 0.),
            linear_color_stop(behind, 1.),
        )))
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .pr(px(ROW_BUTTON_INSET))
                .rounded_r(theme.metrics.row_radius)
                .bg(behind)
                .child(button),
        )
}

/// Scrolls `scrolled` with the wheel or the touchpad.
pub fn scroll_wheel(
    this: &mut Companion,
    scrolled: Scrolled,
    event: &ScrollEvent,
    cx: &mut Context<Companion>,
) {
    this.scroll_by(scrolled, wheel_delta(event), cx);
}

/// How far down the wheel or the touchpad scrolls, in pixels.
pub fn wheel_delta(event: &ScrollEvent) -> f32 {
    -f32::from(event.delta.pixel_delta(px(SCROLL_LINE)).y)
}

/// A view's top and bottom fade into what is behind it, `color`, where its content is
/// scrolled out of it, each growing in with how far there is to scroll (`beyond` the top, the
/// bottom), and showing as much as what it covers. Painted in the body's own color, it would
/// stand out on a body tinted or jellied out of its bounds.
pub fn edge_fades(beyond: [f32; 2], shown: [f32; 2], color: Hsla) -> [Div; 2] {
    let clear = Hsla { a: 0., ..color };
    let fade = |strength: f32, shown: f32, angle: f32| {
        div()
            .opacity((strength / EDGE_FADE).clamp(0., 1.) * shown)
            .absolute()
            .left_0()
            .right_0()
            .h(px(EDGE_FADE))
            .bg(linear_gradient(
                angle,
                linear_color_stop(color, 0.),
                linear_color_stop(clear, 1.),
            ))
    };
    [
        fade(beyond[0], shown[0], TOWARDS_BOTTOM).top_0(),
        fade(beyond[1], shown[1], TOWARDS_TOP).bottom_0(),
    ]
}

/// Whether `p` is over the grip of the scrollbar of a view scrolling as `scroll`, in a body
/// with these bounds.
pub fn over_scrollbar(body: Bounds<Pixels>, p: Point<Pixels>, scroll: Scroll) -> bool {
    let (x, y) = (f32::from(p.x), f32::from(p.y));
    let right = f32::from(body.right()) - BORDER - scroll.right;
    let top = f32::from(body.top()) + BORDER + scroll.top;
    (right - LIST_INSET - SCROLLBAR_GRIP..=right).contains(&x)
        && (top..=top + scroll.view).contains(&y)
}

/// A thin thumb along the right edge of a view scrolling as `scroll`, scrolled this far, when
/// its content doesn't all fit. Its grip reaches the panel's edge, and keeps what is
/// underneath from taking the click.
pub fn scrollbar(
    scrolled: Scrolled,
    scroll: Scroll,
    value: f32,
    shown: f32,
    cx: &Context<Companion>,
) -> Option<impl IntoElement> {
    let colors = cx.theme().colors;
    let (top, length) = scroll.thumb(value)?;
    Some(
        div()
            .id(match scrolled {
                Scrolled::List => "scrollbar",
                Scrolled::Details => "details-scrollbar",
                Scrolled::Text => "text-scrollbar",
            })
            .opacity(shown)
            .absolute()
            // The text's is in its box.
            .top(px(if scrolled == Scrolled::Text {
                0.
            } else {
                scroll.top
            }))
            .h(px(scroll.view))
            .right_0()
            .w(px(LIST_INSET + SCROLLBAR_GRIP))
            .occlude()
            .on_scroll(
                cx.listener(move |this, event, _, cx| scroll_wheel(this, scrolled, event, cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.grab_scrollbar(scrolled, f32::from(event.position.y), cx);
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

/// A clip on its way to a collection, and what follows the cursor.
#[derive(Clone)]
pub struct DraggedClip {
    pub id: ClipId,
    name: SharedString,
    /// Where the row was grabbed: GPUI draws this from the row's corner, so the pill is put
    /// back under the cursor.
    grab: Point<Pixels>,
}

impl Render for DraggedClip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let pill = div()
            .max_w(px(DRAGGED_MAX_WIDTH))
            .h(px(CHIP_HEIGHT))
            .px(px(CHIP_PADDING))
            .flex()
            .items_center()
            .rounded_full()
            .bg(colors.bubble)
            .border_1()
            .border_color(colors.bubble_border)
            .font_family(theme.font_family)
            .text_size(px(CHIP_TEXT_SIZE))
            .text_color(colors.text)
            .child(div().truncate().child(self.name.clone()));
        div()
            .pl(self.grab.x + px(DRAGGED_NUDGE))
            .pt(self.grab.y + px(DRAGGED_NUDGE))
            .child(pill)
    }
}

/// A tab. A `swollen` copy of it is drawn over it, in its place: the tab itself is then
/// left blank, hover included.
fn chip(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    active: bool,
    outline: Hsla,
    swollen: Option<Div>,
    colors: &ui::Colors,
) -> Stateful<Div> {
    let hover = colors.chip_hover;
    let text = colors.text;
    let blank = swollen.is_some();
    div()
        .id(id)
        .relative()
        .flex_none()
        .h(px(CHIP_HEIGHT))
        .px(px(CHIP_PADDING))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(CHIP_TEXT_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .whitespace_nowrap()
        .bg(if active {
            colors.chip_active
        } else {
            colors.chip
        })
        .text_color(if active {
            colors.text
        } else {
            colors.text_muted
        })
        .when(!active && !blank, |chip| {
            chip.hover(move |chip| chip.bg(hover).text_color(text))
        })
        .when(blank, |chip| {
            chip.bg(Hsla::transparent_black())
                .text_color(Hsla::transparent_black())
        })
        .when(outline.a > 0., |chip| chip.child(dashed_outline(outline)))
        .child(label)
        .children(swollen)
}

/// A capsule's outline in dashes, longer than a dashed border's, which GPUI ties to its
/// width.
fn dashed_outline(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let half = px(OUTLINE_WIDTH / 2.);
            let (left, right) = (bounds.left() + half, bounds.right() - half);
            let (top, bottom) = (bounds.top() + half, bounds.bottom() - half);
            let radius = (bottom - top) / 2.;
            let radii = point(radius, radius);
            let mut builder = PathBuilder::stroke(px(OUTLINE_WIDTH))
                .dash_array(&[px(OUTLINE_DASH), px(OUTLINE_GAP)]);
            builder.move_to(point(left + radius, top));
            builder.line_to(point(right - radius, top));
            builder.arc_to(radii, px(0.), false, true, point(right - radius, bottom));
            builder.line_to(point(left + radius, bottom));
            builder.arc_to(radii, px(0.), false, true, point(left + radius, top));
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The "+1" rising over a tab a clip was dropped on.
fn plus_one(rig: &Rig, colors: &ui::Colors) -> impl IntoElement {
    let plus_one = &rig.plus_one;
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(PLUS_ONE_TOP + plus_one.y.value()))
        .flex()
        .justify_center()
        .opacity(plus_one.opacity.value().clamp(0., 1.))
        .text_size(px(PLUS_ONE_TEXT_SIZE * plus_one.scale.value().max(0.)))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(colors.text)
        .child("+1")
}

/// Where a collection's name is typed, as wide as a tab with a short name.
fn naming_field(input: &Entity<TextInput>, colors: &ui::Colors) -> gpui::AnyElement {
    div()
        .flex_none()
        .w(px(NAMING_WIDTH))
        .h(px(CHIP_HEIGHT))
        .px(px(CHIP_PADDING))
        .flex()
        .items_center()
        .rounded_full()
        .bg(colors.search)
        .border_1()
        .border_color(colors.search_border)
        .text_size(px(CHIP_TEXT_SIZE))
        .text_color(colors.text)
        .child(input.clone())
        .into_any_element()
}

/// A deleted collection's tab narrowing to nothing as it fades, the gap before it closing too.
fn closing_tab(closed: &ClosedTab, open: f32, colors: &ui::Colors) -> gpui::AnyElement {
    let open = open.clamp(0., 1.);
    chip(
        "tab-closing",
        closed.name.clone(),
        closed.active,
        Hsla::transparent_black(),
        None,
        colors,
    )
    .w(px(closed.width * open))
    .ml(px(-CHIP_GAP * (1. - open)))
    .overflow_hidden()
    .opacity(open)
    .into_any_element()
}

/// The tabs under the search field: Favorites, History, then each other collection; a
/// collection takes the clips and files dropped on it, and the + at the end makes a new one.
fn chips(
    rig: &Rig,
    tab: Tab,
    collections: &[Collection],
    tabs_scroll: &ScrollHandle,
    naming: Option<Naming>,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let drop = colors.chip_drop;
    let text = colors.text;
    let none = Hsla::transparent_black();
    let outline = if cx.has_active_drag() {
        colors.chip_outline
    } else {
        none
    };
    let history = chip(
        "tab-history",
        SharedString::from("History"),
        tab == Tab::History,
        none,
        None,
        &colors,
    )
    .on_click(cx.listener(|this, _, _, cx| this.show_tab(Tab::History, cx)));
    let rising = rig
        .plus_one
        .tab
        .filter(|_| rig.plus_one.opacity.value() > 0.01);
    let renaming = naming.and_then(|naming| naming.renaming.map(|id| (id, naming.input)));
    let (favorites, collections): (Vec<_>, Vec<_>) = collections
        .iter()
        .partition(|collection| collection.id == CollectionId::FAVORITES);
    let tab_of =
        |collection: &Collection| {
            let id = collection.id;
            if let Some((_, input)) = renaming.filter(|(renamed, _)| *renamed == id) {
                return naming_field(input, &colors);
            }
            let shown = Tab::Collection(id);
            let favorites = id == CollectionId::FAVORITES;
            let scale = rig.swell.scale(id.number());
            let swelling = scale != 1.;
            let label_of = |color: Hsla, scale: f32| {
                if favorites {
                    icon(IconName::StarFill, color)
                        .size(px(STAR_ICON * scale))
                        .into_any_element()
                } else {
                    SharedString::from(collection.name.clone()).into_any_element()
                }
            };
            let color = if swelling {
                none
            } else if tab == shown {
                colors.text
            } else {
                colors.text_muted
            };
            let label = label_of(color, 1.);
            // It swells over its place in the row, which stays the same: the tabs beside don't
            // move. The swollen tab is drawn over it, the cursor still on it.
            let swollen = swelling.then(|| {
                let grow = CHIP_HEIGHT * (scale - 1.) / 2.;
                div()
                    .absolute()
                    .top(px(-grow))
                    .bottom(px(-grow))
                    .left(px(-grow))
                    .right(px(-grow))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(if tab == shown {
                        colors.chip_active
                    } else {
                        colors.chip_hover
                    })
                    .text_size(px(CHIP_TEXT_SIZE * scale))
                    .text_color(colors.text)
                    .whitespace_nowrap()
                    .child(label_of(colors.text, scale))
            });
            chip(
                ("tab-collection", id.number()),
                label,
                tab == shown,
                outline,
                swollen,
                &colors,
            )
            // An icon alone: round, like the +.
            .when(favorites, |chip| {
                chip.w(px(CHIP_HEIGHT)).px_0().justify_center()
            })
            .when(rising == Some(id.number()), |chip| {
                chip.child(plus_one(rig, &colors))
            })
            .drag_over::<DraggedClip>(move |chip, _, _, _| chip.bg(drop).text_color(text))
            .drag_over::<ExternalPaths>(move |chip, _, _, _| chip.bg(drop).text_color(text))
            .on_drop(cx.listener(move |this, dragged: &DraggedClip, _, cx| {
                this.drop_clip(id, dragged.id, cx)
            }))
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _, cx| {
                this.drop_files(Some(id), paths, cx)
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.show_tab(shown, cx)))
            // The favorites are always there, as they are.
            .when(!favorites, |chip| {
                chip.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(Target::Collection(id), event.position, cx)
                    }),
                )
            })
            .into_any_element()
        };
    let favorites = favorites.into_iter().map(tab_of);
    let mut collections: Vec<_> = collections.into_iter().map(tab_of).collect();
    if let Some(closed) = &rig.closing.tab {
        collections.insert(
            closed.index.min(collections.len()),
            closing_tab(closed, rig.closing.open.value(), &colors),
        );
    }
    let end = new_collection(rig, naming, cx);
    // The scroller only measures and clips: the wheel moves a spring, and the scroller follows it.
    let max = f32::from(tabs_scroll.max_offset().x);
    let offset = rig.tabs_offset.value().clamp(0., max);
    tabs_scroll.set_offset(point(px(-offset), px(0.)));
    let beyond = [offset, max - offset];
    let clear = Hsla {
        a: 0.,
        ..colors.body
    };
    // The scroller clips past its swell room: the fade covers that room too, solid. It stays
    // opaque, so the clipped edge never shows through, and narrows as less is left beyond.
    let fade = |beyond: f32, angle: f32| {
        let gradient = div()
            .w(px(beyond.clamp(0., TABS_FADE)))
            .h_full()
            .bg(linear_gradient(
                angle,
                linear_color_stop(clear, 0.),
                linear_color_stop(colors.body, 1.),
            ));
        let room = div().w(px(SWELL_ROOM)).h_full().bg(colors.body);
        div()
            .when(beyond < 0.5, |fade| fade.invisible())
            .absolute()
            .bottom(px(SWELL_ROOM))
            .h(px(CHIP_HEIGHT))
            .flex()
            .map(|fade| {
                if angle == TOWARDS_LEFT {
                    fade.child(room).child(gradient)
                } else {
                    fade.child(gradient).child(room)
                }
            })
    };
    // The row reaches up over the search field's margin: the tabs' scroller clips what goes
    // past it, the rising "+1" too.
    div()
        .opacity(opacity(&rig.search))
        .absolute()
        .top(px(CHIPS_TOP - PLUS_ONE_ROOM + rig.search.offset.value()))
        .left(px(SEARCH_INSET))
        .right(px(SEARCH_INSET))
        .h(px(CHIP_HEIGHT + PLUS_ONE_ROOM + SWELL_ROOM))
        .flex()
        .items_end()
        .gap(px(CHIP_GAP))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .mx(px(-SWELL_ROOM))
                .child(
                    div()
                        .id("tabs")
                        .size_full()
                        .pt(px(PLUS_ONE_ROOM))
                        .pb(px(SWELL_ROOM))
                        .px(px(SWELL_ROOM))
                        .flex()
                        .items_end()
                        .gap(px(CHIP_GAP))
                        .overflow_x_scroll()
                        .track_scroll(tabs_scroll)
                        .on_scroll(cx.listener(scroll_tabs))
                        .children(favorites)
                        .child(history)
                        .children(collections),
                )
                .child(fade(beyond[0], TOWARDS_LEFT).left_0())
                .child(fade(beyond[1], TOWARDS_RIGHT).right_0()),
        )
        .child(div().flex_none().mb(px(SWELL_ROOM)).child(end))
}

/// A wheel turned either way scrolls the tabs sideways.
fn scroll_tabs(
    this: &mut Companion,
    event: &ScrollEvent,
    _: &mut Window,
    _: &mut Context<Companion>,
) {
    let delta = event.delta.pixel_delta(px(SCROLL_LINE));
    let [x, y] = [f32::from(delta.x), f32::from(delta.y)];
    this.scroll_tabs_by(-if x == 0. { y } else { x });
}

/// The + at the end of the tabs, which morphs into the field where a new collection's name
/// is typed, and back.
fn new_collection(rig: &Rig, naming: Option<Naming>, cx: &Context<Companion>) -> impl IntoElement {
    let colors = cx.theme().colors;
    let morph = rig.new_field.value();
    let shown = morph.clamp(0., 1.);
    let input = naming
        .filter(|naming| naming.renaming.is_none())
        .map(|naming| naming.input.clone());
    let typing = input.is_some();
    div()
        .id("new-collection")
        .relative()
        .flex_none()
        .w(px(CHIP_HEIGHT + NAMING_GROWTH * morph.max(0.)))
        .h(px(CHIP_HEIGHT))
        .px(px(CHIP_PADDING * shown))
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded_full()
        .bg(mix(colors.chip, colors.search, shown))
        .border_1()
        .border_color(Hsla {
            a: colors.search_border.a * shown,
            ..colors.search_border
        })
        .text_size(px(CHIP_TEXT_SIZE))
        .text_color(colors.text)
        .when(!typing, |plus| {
            plus.cursor_pointer()
                .hover(|plus| plus.bg(colors.chip_hover))
                .on_click(cx.listener(|this, _, window, cx| this.start_naming(window, cx)))
        })
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity((1. - 2. * shown).clamp(0., 1.))
                .child(icon(IconName::Plus, colors.text_muted).size(px(PLUS_ICON))),
        )
        .children(input.map(|input| {
            div()
                .flex_1()
                .min_w_0()
                .opacity(((shown - 0.4) / 0.6).clamp(0., 1.))
                .child(input)
        }))
}

/// From `from` at 0 to `to` at 1.
fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    Hsla {
        h: lerp(from.h, to.h),
        s: lerp(from.s, to.s),
        l: lerp(from.l, to.l),
        a: lerp(from.a, to.a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_show_that_more_lines_follow() {
        assert_eq!(title("npm install"), "npm install");
        assert_eq!(title("\n  impl Tray {\n\n}\n"), "impl Tray {…");
        assert_eq!(title("  hello  \n\n  "), "hello");
        assert_eq!(title(""), "");
    }
}
