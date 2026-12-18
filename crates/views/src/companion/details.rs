//! A clip's details: all of its content, larger, and what is known about it. Opened from the
//! clip's menu, it grows out of the clip's row to fill the panel, and shrinks back into it.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Div, Hsla, Image, ImageFormat, InteractiveElement, IntoElement,
    MouseButton, ObjectFit, ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, StyledImage, canvas, container_query, div, img, prelude::FluentBuilder, px, rgba,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use state::{Clip, Clips, Color, Kind, LinkPage};
use ui::{ActiveTheme, IconName, icon};

use super::Companion;
use super::panel::Scrolled;
use super::panel::{
    self, BORDER, COG, COG_ICON, FOOTER_HEIGHT, HEADER_INSET, LIST_INSET, ROW_HEIGHT, ROW_PADDING,
    ROW_TEXT_SIZE, SMALL_TEXT_SIZE, TILE, TILE_RADIUS, TITLE_SIZE,
};
use super::rig::Rig;

/// The row is gone by the time it is this far grown.
const ROW_GONE_AT: f32 = 0.35;
/// The page shows from this far on.
const PAGE_SHOWS_FROM: f32 = 0.25;
/// Grown from here on: the preview takes over from the tile grown into it.
const GROWN: f32 = 0.999;
const INSET: f32 = 10.;
const GAP: f32 = 10.;
const TITLE_GAP: f32 = 4.;
// The footer's pills.
const BUTTON_PADDING: f32 = 11.;
const BUTTON_GAP: f32 = 6.;
const BUTTON_ICON: f32 = 12.;
const BUTTONS_GAP: f32 = 6.;
/// How long what was copied says so.
const COPIED_FOR: Duration = Duration::from_millis(1200);
const NOTATION_LABEL_WIDTH: f32 = 46.;
const NOTATION_ICON: f32 = 12.;
// Hover group: a notation's copy icon lights up over its line.
const NOTATION: &str = "notation";
const PREVIEW_RADIUS: f32 = 10.;
/// An image clips itself to the corners: its frame's do not cut what it holds. Inside the
/// frame's border.
const IMAGE_RADIUS: f32 = PREVIEW_RADIUS - BORDER;
const PREVIEW_PADDING: f32 = 10.;
/// Between a link's page title and the link.
const LINK_GAP: f32 = 2.;
/// The tallest a preview gets: past it, an image shrinks and a text scrolls in its box.
const PREVIEW_MAX_HEIGHT: f32 = 220.;
const SWATCH_HEIGHT: f32 = 96.;
const INFO_ROW_HEIGHT: f32 = 30.;
const INFO_PADDING: f32 = 10.;
/// SVG code drawn in its line. A sixth of it is margin on each side, taken back on the right to
/// line up with the values above and below.
const INFO_DRAWING: f32 = 28.;
const INFO_DRAWING_MARGIN: f32 = INFO_DRAWING / 6.;
const APP_ICON: f32 = 14.;
const APP_ICON_GAP: f32 = 6.;
/// A link's image while it loads: most pages' images are this wide for their height.
const LINK_IMAGE_RATIO: f32 = 1.91;
const LINK_IMAGE_FADE: Duration = Duration::from_millis(250);
/// The loading link image's glow, from dim to bright and back.
const LOADING_PULSE: f32 = 1.4;
const LOADING_OPACITY: [f32; 2] = [0.35, 0.8];
/// Past this, the text shown stops: laying out more would stall the frame.
const SHOWN_CHARS: usize = 20_000;
/// Past this, the files listed stop: each is looked at on the disk.
const SHOWN_FILES: usize = 100;
const FILE_ICON: f32 = 14.;
/// An image file's thumbnail, and the place of the others' icon.
const FILE_TILE: f32 = 20.;
const FILE_TILE_RADIUS: f32 = 4.;
const FILE_ROW_PADDING: f32 = 8.;

pub struct Details {
    pub clip: Clip,
    /// An image clip's full image, and its size as PNG.
    pub image: Option<(Arc<Image>, usize)>,
    /// A link's page image: looked for, found or not.
    pub link_image: Option<LinkPreview>,
    /// A link's page title, once found.
    pub title: Option<String>,
    /// The files copied, as found on the disk when the details opened.
    pub files: Vec<CopiedFile>,
    pub measured: Rc<Measured>,
    /// The row's top in the list when it was opened: it shrinks back there if the row is no
    /// longer shown.
    pub from: f32,
    /// Going back to the list: it stays until the list is back in place.
    pub closing: bool,
    /// The color's notation last copied, by its place among them, or the image's text, and when:
    /// it says so a moment.
    pub copied: Option<(usize, Instant)>,
}

/// The page's heights, as last laid out.
#[derive(Default)]
pub struct Measured {
    /// All that scrolls.
    content: Cell<f32>,
    preview: Cell<f32>,
    /// The text in the preview's box.
    text: Cell<f32>,
    /// The preview's box inside its border, whose width the text wraps at.
    inside: Cell<f32>,
}

/// Where the details scroll, in a panel this tall.
pub fn scroll(details: Option<&Details>, panel_height: f32, cx: &App) -> panel::Scroll {
    let header = f32::from(cx.theme().metrics.panel_header);
    panel::Scroll {
        top: header,
        view: panel_height - 2. * BORDER - header - details.map_or(0., footer_height),
        content: details.map_or(0., |details| details.measured.content.get()),
        right: 0.,
    }
}

/// Where the text in the preview's box scrolls, with the page scrolled this far.
pub fn text_scroll(details: Option<&Details>, scrolled: f32, cx: &App) -> panel::Scroll {
    let content = details.map_or(0., |details| details.measured.text.get());
    panel::Scroll {
        top: f32::from(cx.theme().metrics.panel_header) - scrolled + BORDER,
        view: content.min(PREVIEW_MAX_HEIGHT - 2. * BORDER),
        content,
        right: INSET + BORDER,
    }
}

impl Details {
    pub fn new(clip: Clip, png: Option<Vec<u8>>, from: f32) -> Self {
        Self {
            image: png.map(|png| {
                let size = png.len();
                (Arc::new(Image::from_bytes(ImageFormat::Png, png)), size)
            }),
            link_image: (clip.kind == Kind::Link).then(|| LinkPreview::Loading(Instant::now())),
            title: None,
            files: if clip.kind == Kind::Files {
                Kind::paths(&clip.content)
                    .take(SHOWN_FILES)
                    .map(CopiedFile::at)
                    .collect()
            } else {
                Vec::new()
            },
            clip,
            measured: Rc::default(),
            from,
            closing: false,
            copied: None,
        }
    }
}

/// A file or folder of a `Files` clip.
pub struct CopiedFile {
    pub path: PathBuf,
    name: SharedString,
    found: Found,
}

enum Found {
    /// A file, this many bytes.
    File(u64),
    Folder,
    /// No longer there.
    Gone,
}

impl CopiedFile {
    fn at(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            // A drive's root has no name: it goes by its path.
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
                .into(),
            found: match std::fs::metadata(path) {
                Ok(metadata) if metadata.is_dir() => Found::Folder,
                Ok(metadata) => Found::File(metadata.len()),
                Err(_) => Found::Gone,
            },
        }
    }
}

/// A link's page image, while it is looked for and once it is found.
pub enum LinkPreview {
    /// Looked for since then.
    Loading(Instant),
    Found {
        image: Arc<Image>,
        /// Its width over its height.
        ratio: f32,
        found_at: Instant,
    },
    Missing,
}

impl Details {
    /// Takes the image's text from the `shown` clips if it was read since the details opened.
    pub fn follow(&mut self, shown: &[Clip]) {
        if let Some(image) = &mut self.clip.image
            && image.text.is_none()
        {
            image.text = shown
                .iter()
                .find(|clip| clip.id == self.clip.id)
                .and_then(|clip| clip.image.as_ref()?.text.clone());
        }
    }

    pub fn set_link_page(&mut self, page: LinkPage) {
        self.title = page.title;
        self.link_image = Some(match page.image {
            Some(image) => LinkPreview::Found {
                ratio: image.width as f32 / image.height.max(1) as f32,
                image: Arc::new(Image::from_bytes(
                    if image.png {
                        ImageFormat::Png
                    } else {
                        ImageFormat::Jpeg
                    },
                    image.bytes,
                )),
                found_at: Instant::now(),
            },
            None => LinkPreview::Missing,
        });
    }
}

/// The list's opacity as the details grow over it.
pub fn list_opacity(rig: &Rig) -> f32 {
    (1. - rig.page.value()).clamp(0., 1.)
}

/// The details' page, in the panel's content `size`: a header like the list's, the content
/// scrolling under it, and a footer if the clip has actions of its own. It grows out of the
/// clip's `row`, laid out as listed, whose top is `from` in the panel's content.
pub fn render(
    details: &Details,
    rig: &Rig,
    size: [f32; 2],
    row: Div,
    from: f32,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let clip = &details.clip;
    let id = clip.id;
    let closing = details.closing;

    let grown = rig.page.value().clamp(0., 1.);
    let morphing = grown < GROWN;
    let lerp = |row: f32, page: f32| row + (page - row) * grown;
    let row_width = size[0] - 2. * LIST_INSET;
    let left = lerp(LIST_INSET, 0.);
    let radius = lerp(
        f32::from(theme.metrics.row_radius),
        rig.geometry.panel_radius - BORDER,
    );
    // The row's highlight fades into the body.
    let highlight = Hsla {
        a: colors.row_hover.a * (1. - grown),
        ..colors.row_hover
    };

    // The arrow lines up with the list's title.
    let back = div()
        .id("details-back")
        .flex_none()
        .ml(px((COG_ICON - COG) / 2.))
        .size(px(COG))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(!closing, |back| {
            back.cursor_pointer()
                .hover(|back| back.bg(colors.chip_hover))
                .on_click(cx.listener(|this, _, _, _| this.close_details()))
        })
        .child(icon(IconName::ArrowLeft, colors.text_muted).size(px(COG_ICON)));
    let header = div()
        .flex_none()
        .h(theme.metrics.panel_header)
        .pl(px(HEADER_INSET.0))
        .pr(px(HEADER_INSET.1))
        .flex()
        .items_center()
        .gap(px(TITLE_GAP))
        .text_size(px(TITLE_SIZE))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(back)
        .child(label(details));

    let scrolled = rig.details_scroll.value();
    let scroll = scroll(Some(details), size[1] + 2. * BORDER, cx);
    let measured = &details.measured;
    let has_footer = extras(details).next().is_some();
    let content = div()
        .absolute()
        .top(px(-scrolled))
        .left_0()
        .right_0()
        .px(px(INSET))
        .when(has_footer, |content| content.pb(px(INSET)))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(measure({
            let measured = measured.clone();
            move |height| measured.content.set(height)
        }))
        // Hidden while the row's tile grows into it, and measured for that.
        .child(
            div()
                .relative()
                .when(morphing, |preview| preview.opacity(0.))
                .child(measure({
                    let measured = measured.clone();
                    move |height| measured.preview.set(height)
                }))
                .child(preview(
                    details,
                    size[0] - 2. * INSET,
                    [scrolled, rig.text_scroll.value()],
                    rig.text_scrollbar.value().clamp(0., 1.),
                    cx,
                )),
        )
        .children(notations(details, cx))
        .child(info(details, cx));
    let body =
        div()
            .id("details-body")
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event, _, cx| {
                panel::scroll_wheel(this, Scrolled::Details, event, cx)
            }))
            .child(content)
            // Only as wide as the content: without a footer, they would show past the panel's
            // rounded corners.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(INSET))
                    .right(px(INSET))
                    .children(panel::edge_fades(
                        [scrolled, scroll.max() - scrolled],
                        [1., 1.],
                        colors.body,
                    )),
            );

    // Concentric with the panel's rounded corner, as the list's cog.
    let corner_inset = rig.geometry.panel_radius - BORDER - COG / 2.;
    let extras = extras(details).map(|extra| {
        let id_name = match extra {
            Extra::CopyText => "details-copy-text",
            Extra::Open => "details-open",
            Extra::ShowInFolder => "details-show",
        };
        let (glyph, label) = if extra == Extra::CopyText && just_copied(details, 0) {
            (IconName::Check, "Copied")
        } else {
            (extra.icon(), extra.label())
        };
        button(id_name, glyph, label, closing, cx).when(!closing, |button| {
            button.on_click(cx.listener(move |this, _, _, cx| this.run_extra(id, extra, cx)))
        })
    });
    let footer = div()
        .flex_none()
        .h(px(footer_height(details)))
        .pr(px(corner_inset))
        .pb(px(corner_inset))
        .flex()
        .items_end()
        .justify_end()
        .gap(px(BUTTONS_GAP))
        .children(extras);

    // Laid out at its full size, it hangs from the growing box's top, which only reveals it.
    let page = div()
        .absolute()
        .top_0()
        .left(px(-left))
        .w(px(size[0]))
        .h(px(size[1]))
        .opacity(showing(grown))
        .flex()
        .flex_col()
        .text_color(colors.text)
        .child(header)
        .child(body)
        .child(footer)
        .when(!closing, |page| {
            page.children(panel::scrollbar(
                Scrolled::Details,
                scroll,
                scrolled,
                rig.scrollbar.value().clamp(0., 1.),
                cx,
            ))
        });

    div()
        .id("details")
        .absolute()
        .left(px(left))
        .top(px(lerp(from, 0.)))
        .w(px(lerp(row_width, size[0])))
        .h(px(lerp(ROW_HEIGHT, size[1])))
        // Off the pixel grid, it glides to rest instead of sitting on its last pixel.
        .pixel_snap(false)
        .overflow_hidden()
        .rounded(px(radius))
        .bg(colors.body.blend(highlight))
        // In the list's place, it takes the mouse from it until it goes back.
        .when(!closing, |details| {
            details
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        })
        .child(page)
        .when(morphing, |growing| {
            growing.child(growing_preview(
                details,
                grown,
                left,
                [scrolled, rig.text_scroll.value()],
                size,
                cx,
            ))
        })
        .child(
            row.absolute()
                .top_0()
                .left(px(LIST_INSET - left))
                .w(px(row_width))
                .opacity(fading(grown)),
        )
}

/// Notes the height its parent is laid out at.
fn measure(height: impl Fn(f32) + 'static) -> impl IntoElement {
    canvas(
        move |bounds, _, _| height(f32::from(bounds.size.height)),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// `frame`, noting how wide it is inside its border.
fn noting_inside(frame: Div, details: &Details) -> Div {
    let measured = details.measured.clone();
    frame.relative().child(
        canvas(
            move |bounds, _, _| measured.inside.set(f32::from(bounds.size.width)),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full(),
    )
}

/// How far the page shows, `grown` this far.
fn showing(grown: f32) -> f32 {
    ((grown - PAGE_SHOWS_FROM) / (1. - PAGE_SHOWS_FROM)).clamp(0., 1.)
}

/// How far the row still shows, `grown` this far.
fn fading(grown: f32) -> f32 {
    (1. - grown / ROW_GONE_AT).clamp(0., 1.)
}

/// The row's tile growing into the preview, `grown` this far, in the box growing out of the
/// row whose page is `left` of it, and the page and the preview's text scrolled this far. The
/// preview's height comes from the last layout, its place as far as the body shows it.
fn growing_preview(
    details: &Details,
    grown: f32,
    left: f32,
    [scrolled, text_scrolled]: [f32; 2],
    size: [f32; 2],
    cx: &Context<Companion>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let clip = &details.clip;
    let lerp = |tile: f32, preview: f32| tile + (preview - tile) * grown;

    let header = f32::from(theme.metrics.panel_header);
    let width = size[0] - 2. * INSET;
    let top = header - scrolled;
    let height = details.measured.preview.get();
    let shown_top = top.max(header);
    let shown_height = ((top + height).min(size[1] - footer_height(details)) - shown_top).max(0.);
    let radius = lerp(TILE_RADIUS, PREVIEW_RADIUS);
    let inner = radius - BORDER;
    // As wide as the preview's text, which wraps there: a border is not quite `BORDER` wide
    // on the device's pixels, and a line that just fits would wrap a word earlier.
    let inside = match details.measured.inside.get() {
        measured if measured > 0. => measured,
        _ => width - 2. * BORDER,
    };

    let frame = preview_frame(&colors)
        .relative()
        .size_full()
        .rounded(px(radius));
    let frame = match clip.kind {
        // From the tile's crop to the whole image.
        Kind::Image => frame.when_some(image_source(details), |frame, source| {
            frame
                .child(
                    img(source.clone())
                        .absolute()
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .rounded(px(inner))
                        .opacity(1. - grown),
                )
                .child(
                    img(source)
                        .absolute()
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                        .rounded(px(inner))
                        .opacity(grown),
                )
        }),
        Kind::Color => frame.when_some(Kind::color(&clip.content), |frame, hex| {
            panel::swatch(frame, rgba(hex).into(), inner, &colors)
        }),
        // The glyph gives way to the text, laid out as in the preview and revealed.
        _ => frame
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(fading(grown))
                    .children(panel::tile_glyph(clip, &colors)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(top - shown_top - text_scrolled))
                    .left_0()
                    .w(px(inside))
                    .opacity(showing(grown))
                    .child(text_contents(details, width, cx)),
            ),
    };
    div()
        .absolute()
        .left(px(lerp(LIST_INSET + ROW_PADDING, INSET) - left))
        .top(px(lerp((ROW_HEIGHT - TILE) / 2., shown_top)))
        .w(px(lerp(TILE, width)))
        .h(px(lerp(TILE, shown_height)))
        .child(frame)
}

/// What is done with a clip besides copying and pasting it, as its kind allows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
    /// The text read in an image.
    CopyText,
    /// A link in the browser, an image or a file with its app.
    Open,
    /// Files in an Explorer window on their folder.
    ShowInFolder,
}

impl Extra {
    fn icon(self) -> IconName {
        match self {
            Self::CopyText => IconName::Copy,
            Self::Open => IconName::ArrowUpRightFromSquare,
            Self::ShowInFolder => IconName::Folder,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CopyText => "Copy text",
            Self::Open => "Open",
            Self::ShowInFolder => "Show in folder",
        }
    }
}

/// What the footer offers, as the clip's kind allows and from what was found on the disk: a file
/// only if it is alone and still there, a folder if any of the files is.
fn extras(details: &Details) -> impl Iterator<Item = Extra> + use<> {
    let clip = &details.clip;
    let there = details
        .files
        .iter()
        .any(|file| !matches!(file.found, Found::Gone));
    let (open, show) = match clip.kind {
        Kind::Link => (true, false),
        Kind::Image => (clip.image.is_some(), false),
        Kind::Files => (there && details.files.len() == 1, there),
        Kind::Text | Kind::Code | Kind::Color => (false, false),
    };
    let has_text = clip
        .image
        .as_ref()
        .and_then(|image| image.text.as_ref())
        .is_some_and(|text| !text.is_empty());
    [
        (Extra::CopyText, has_text),
        (Extra::Open, open),
        (Extra::ShowInFolder, show),
    ]
    .into_iter()
    .filter_map(|(extra, offered)| offered.then_some(extra))
}

/// Without actions, only the margin under the content is left of the footer.
fn footer_height(details: &Details) -> f32 {
    if extras(details).next().is_some() {
        FOOTER_HEIGHT
    } else {
        INSET
    }
}

/// A pill of the footer. Once the page is on its way out, it no longer takes the mouse.
fn button(
    id: &'static str,
    name: IconName,
    label: &'static str,
    closing: bool,
    cx: &Context<Companion>,
) -> Stateful<Div> {
    let colors = cx.theme().colors;
    div()
        .id(id)
        .h(px(COG))
        .px(px(BUTTON_PADDING))
        .flex()
        .items_center()
        .gap(px(BUTTON_GAP))
        .rounded_full()
        .bg(colors.chip)
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .when(!closing, |button| {
            button
                .cursor_pointer()
                .hover(|button| button.bg(colors.chip_hover))
        })
        .child(icon(name, colors.text).size(px(BUTTON_ICON)))
        .child(label)
}

/// Whether the color's notation in this place, or the image's text, was copied a moment ago.
fn just_copied(details: &Details, notation: usize) -> bool {
    details
        .copied
        .is_some_and(|(copied, at)| copied == notation && at.elapsed() < COPIED_FOR)
}

/// A color in each notation, a line each, copied with a click.
fn notations(details: &Details, cx: &Context<Companion>) -> Option<impl IntoElement> {
    let clip = &details.clip;
    let color = Color::parse(&clip.content).filter(|_| clip.kind == Kind::Color)?;
    let colors = cx.theme().colors;
    let (id, closing) = (clip.id, details.closing);
    let notations = color.notations();
    let last = notations.len() - 1;
    let inner_radius = px(PREVIEW_RADIUS - BORDER);
    Some(
        div()
            .rounded(px(PREVIEW_RADIUS))
            .border_1()
            .border_color(colors.tile_border)
            .text_size(px(SMALL_TEXT_SIZE))
            .children(
                notations
                    .into_iter()
                    .enumerate()
                    .map(move |(i, (label, notation))| {
                        let copied = just_copied(details, i);
                        let shown = notation.clone();
                        div()
                            .id(("notation", i))
                            .group(NOTATION)
                            .h(px(INFO_ROW_HEIGHT))
                            .px(px(INFO_PADDING))
                            .flex()
                            .items_center()
                            .gap(px(GAP))
                            // Its hover stays inside the card's rounded corners.
                            .when(i == 0, |line| line.rounded_t(inner_radius))
                            .when(i == last, |line| line.rounded_b(inner_radius))
                            .when(i < last, |line| {
                                line.border_b_1().border_color(colors.divider)
                            })
                            .when(!closing, |line| {
                                line.cursor_pointer()
                                    .hover(|line| line.bg(colors.row_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_notation(id, i, notation.clone(), cx)
                                    }))
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(NOTATION_LABEL_WIDTH))
                                    .text_color(colors.text_muted)
                                    .child(label),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(shown))
                            .child(
                                icon(
                                    if copied {
                                        IconName::Check
                                    } else {
                                        IconName::Copy
                                    },
                                    if copied {
                                        colors.text
                                    } else {
                                        colors.text_faint
                                    },
                                )
                                .flex_none()
                                .size(px(NOTATION_ICON))
                                .group_hover(NOTATION, |icon| icon.text_color(colors.text)),
                            )
                    }),
            ),
    )
}

/// The clip's content, whole: its text, its image as large as fits, its color.
/// `scrolled` is how far the page and the text in its box are, and `scrollbar_shown` how much
/// the text's scrollbar shows.
fn preview(
    details: &Details,
    width: f32,
    [page_scrolled, text_scrolled]: [f32; 2],
    scrollbar_shown: f32,
    cx: &Context<Companion>,
) -> AnyElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    let frame = preview_frame(&colors);
    match clip.kind {
        Kind::Image => {
            let height = clip.image.as_ref().map_or(PREVIEW_MAX_HEIGHT, |image| {
                (width * image.height as f32 / image.width.max(1) as f32).min(PREVIEW_MAX_HEIGHT)
            });
            frame
                .h(px(height))
                .children(image_source(details).map(|source| {
                    img(source)
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                        .rounded(px(IMAGE_RADIUS))
                }))
                .into_any_element()
        }
        Kind::Color => frame
            .h(px(SWATCH_HEIGHT))
            .when_some(Kind::color(&clip.content), |frame, hex| {
                panel::swatch(frame, rgba(hex).into(), PREVIEW_RADIUS - BORDER, &colors)
            })
            .into_any_element(),
        Kind::Link => noting_inside(frame, details)
            .child(text_contents(details, width, cx))
            .into_any_element(),
        // At most so tall, the rest scrolling in the box.
        Kind::Text | Kind::Code | Kind::Files => {
            let scroll = text_scroll(Some(details), page_scrolled, cx);
            let max = scroll.max();
            let inner = PREVIEW_RADIUS - BORDER;
            let [top, bottom] = panel::edge_fades(
                [text_scrolled, max - text_scrolled],
                [1., 1.],
                colors.body.blend(colors.tile),
            );
            noting_inside(frame, details)
                .max_h(px(PREVIEW_MAX_HEIGHT))
                .on_scroll(
                    cx.listener(|this, event, _, cx| {
                        this.scroll_text(panel::wheel_delta(event), cx)
                    }),
                )
                .child(
                    div()
                        .relative()
                        .top(px(-text_scrolled))
                        .child(measure({
                            let measured = details.measured.clone();
                            move |height| measured.text.set(height)
                        }))
                        .child(text_contents(details, width, cx)),
                )
                .when(max > 0., |frame| {
                    frame
                        .child(top.rounded_t(px(inner)))
                        .child(bottom.rounded_b(px(inner)))
                })
                .when(!details.closing, |frame| {
                    frame.children(panel::scrollbar(
                        Scrolled::Text,
                        scroll,
                        text_scrolled,
                        scrollbar_shown,
                        cx,
                    ))
                })
                .into_any_element()
        }
    }
}

fn preview_frame(colors: &ui::Colors) -> Div {
    div()
        .rounded(px(PREVIEW_RADIUS))
        .bg(colors.tile)
        .border_1()
        .border_color(colors.tile_border)
        .overflow_hidden()
}

/// An image clip's full image, or its thumbnail until it is read.
fn image_source(details: &Details) -> Option<Arc<Image>> {
    details
        .image
        .as_ref()
        .map(|(image, _)| image.clone())
        .or_else(|| {
            details.clip.image.as_ref().map(|image| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    image.thumbnail.to_vec(),
                ))
            })
        })
}

/// The text in a preview `width` wide. A link reads as its page's title, then itself, under
/// the page's image.
fn text_contents(details: &Details, width: f32, cx: &Context<Companion>) -> AnyElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    match clip.kind {
        Kind::Link => {}
        Kind::Files => return files(details, cx).into_any_element(),
        _ => return text_preview(clip, cx).into_any_element(),
    }
    let link = SharedString::from(shown_link(clip.content.trim()).to_owned());
    div()
        .children(link_image(details, width - 2. * BORDER, cx))
        .child(
            text_frame()
                .flex()
                .flex_col()
                .gap(px(LINK_GAP))
                .map(|text| match &details.title {
                    Some(title) => text
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(SharedString::from(title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(SMALL_TEXT_SIZE))
                                .text_color(colors.text_muted)
                                .child(link),
                        ),
                    None => text.child(link),
                }),
        )
        .into_any_element()
}

/// The files copied, a line each: its image or an icon, its name, and its size or what it is.
fn files(details: &Details, cx: &Context<Companion>) -> impl IntoElement {
    let colors = cx.theme().colors;
    let more = Kind::paths(&details.clip.content)
        .count()
        .saturating_sub(details.files.len());
    let clips = Clips::global(cx);
    let clips = clips.read(cx);
    let lines = details.files.iter().map(|file| {
        let (glyph, what) = match file.found {
            Found::File(size) => (IconName::File, bytes(size as usize)),
            Found::Folder => (IconName::Folder, "Folder".to_owned()),
            Found::Gone => (IconName::File, "Missing".to_owned()),
        };
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(
                div()
                    .flex_none()
                    .size(px(FILE_TILE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .map(|tile| match clips.file_image(&file.path) {
                        Some(png) => {
                            tile.child(panel::thumbnail(png, FILE_TILE_RADIUS).size_full())
                        }
                        None => tile.child(icon(glyph, colors.text_muted).size(px(FILE_ICON))),
                    }),
            )
            .child(div().flex_1().min_w_0().child(file.name.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_muted)
                    .child(what),
            )
    });
    let more = (more > 0).then(|| {
        div()
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colors.text_muted)
            .child(format!("And {more} more"))
    });
    let count = details.files.len() + usize::from(more.is_some());
    div()
        .text_size(px(ROW_TEXT_SIZE))
        .children(lines.chain(more).enumerate().map(move |(i, line)| {
            line.px(px(INFO_PADDING))
                .py(px(FILE_ROW_PADDING))
                .when(i + 1 < count, |line| {
                    line.border_b_1().border_color(colors.divider)
                })
        }))
}

/// A link as shown, without its scheme nor the slash of a site alone: `x.com/zed/status/1`
/// for `https://x.com/zed/status/1`, `github.com` for `https://github.com/`.
fn shown_link(link: &str) -> &str {
    let rest = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    rest.strip_suffix('/')
        .filter(|site| !site.contains('/'))
        .unwrap_or(rest)
}

/// A link's page image, `width` wide, or where it will be while it loads: the top of the
/// link's box, over a divider.
fn link_image(details: &Details, width: f32, cx: &Context<Companion>) -> Option<AnyElement> {
    let colors = cx.theme().colors;
    let frame = div().w_full().border_b_1().border_color(colors.tile_border);
    match details.link_image.as_ref()? {
        LinkPreview::Loading(since) => {
            let age = since.elapsed().as_secs_f32();
            let pulse = (age * std::f32::consts::TAU / LOADING_PULSE).cos();
            let [dim, bright] = LOADING_OPACITY;
            Some(
                frame
                    .h(px((width / LINK_IMAGE_RATIO).min(PREVIEW_MAX_HEIGHT)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_faint)
                    .child(
                        div()
                            .opacity(dim + (bright - dim) * (0.5 - pulse / 2.))
                            .child("Loading preview…"),
                    )
                    .into_any_element(),
            )
        }
        LinkPreview::Found {
            image,
            ratio,
            found_at,
        } => {
            let shown = found_at.elapsed().as_secs_f32() / LINK_IMAGE_FADE.as_secs_f32();
            Some(
                frame
                    .h(px((width / ratio).min(PREVIEW_MAX_HEIGHT)))
                    .child(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .rounded_t(px(IMAGE_RADIUS))
                            .opacity(shown.clamp(0., 1.)),
                    )
                    .into_any_element(),
            )
        }
        LinkPreview::Missing => None,
    }
}

/// The clip's text, whole up to a point. Code is monospaced.
fn text_preview(clip: &Clip, cx: &App) -> Div {
    let text: SharedString = match clip.content.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}…", &clip.content[..end]).into(),
        None => clip.content.clone().into(),
    };
    text_frame()
        .when(clip.kind == Kind::Code, |frame| {
            frame.font_family(cx.theme().code_font_family)
        })
        .child(text)
}

fn text_frame() -> Div {
    div().p(px(PREVIEW_PADDING)).text_size(px(ROW_TEXT_SIZE))
}

/// What is known about the clip, a line each.
fn info(details: &Details, cx: &Context<Companion>) -> impl IntoElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    // A click on the app shows only the clips copied from there.
    let source = clip.source_app.as_ref().map_or_else(
        || div().child("Unknown").into_any_element(),
        |app| {
            let filter = app.clone();
            div()
                .id("details-source")
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(APP_ICON_GAP))
                .when(!details.closing, |source| {
                    source
                        .cursor_pointer()
                        .hover(|source| source.underline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.filter_by_source(filter.clone(), cx)
                        }))
                })
                .children(clip.app_icon.as_ref().map(|png| {
                    img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                        .flex_none()
                        .size(px(APP_ICON))
                        .object_fit(ObjectFit::Contain)
                }))
                .child(div().min_w_0().truncate().child(app.clone()))
                .into_any_element()
        },
    );
    let mut lines = vec![
        ("Type", text(label(details))),
        ("Source", source),
        ("Copied", text(copied_on(clip.copied_at))),
    ];
    match clip.kind {
        Kind::Text | Kind::Code => {
            if let Some(png) = &clip.preview {
                let drawing = panel::thumbnail(png, 0.)
                    .flex_none()
                    .size(px(INFO_DRAWING))
                    .mr(px(-INFO_DRAWING_MARGIN));
                lines.push(("Preview", drawing.into_any_element()));
            }
            lines.push(("Characters", text(clip.content.chars().count().to_string())));
            lines.push((
                "Words",
                text(clip.content.split_whitespace().count().to_string()),
            ));
            lines.push(("Lines", text(clip.content.lines().count().to_string())));
        }
        Kind::Link => {
            if let Some(host) = Kind::host(&clip.content) {
                lines.push(("Site", text(host)));
            }
        }
        // As copied: the other notations are above.
        Kind::Color => lines.push(("Value", text(clip.content.trim().to_owned()))),
        Kind::Image => {
            if let Some(image) = &clip.image {
                lines.push((
                    "Dimensions",
                    text(format!("{} × {} px", image.width, image.height)),
                ));
            }
            if let Some((_, size)) = details.image {
                lines.push(("Size", text(bytes(size))));
            }
        }
        Kind::Files => {
            lines.push((
                "Items",
                text(Kind::paths(&clip.content).count().to_string()),
            ));
            if let Some(folder) = Kind::paths(&clip.content)
                .next()
                .and_then(|path| path.parent())
            {
                lines.push(("Location", path(folder.to_string_lossy().into_owned())));
            }
        }
    }
    let count = lines.len();
    div()
        .rounded(px(PREVIEW_RADIUS))
        .border_1()
        .border_color(colors.tile_border)
        .text_size(px(SMALL_TEXT_SIZE))
        .children(lines.into_iter().enumerate().map(|(i, (label, value))| {
            div()
                .h(px(INFO_ROW_HEIGHT))
                .px(px(INFO_PADDING))
                .flex()
                .items_center()
                .gap(px(GAP))
                .when(i + 1 < count, |line| {
                    line.border_b_1().border_color(colors.divider)
                })
                .child(div().flex_none().text_color(colors.text_muted).child(label))
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(value),
                )
        }))
}

fn text(value: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .child(value.into())
        .into_any_element()
}

/// A path, without its middle folders when it is too long for its line.
fn path(value: String) -> AnyElement {
    container_query(move |size, window, _| {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let fits = |path: &str| {
            let run = style.to_run(path.len());
            let line =
                window
                    .text_system()
                    .shape_line(path.to_owned().into(), font_size, &[run], None);
            line.width() <= size.width
        };
        let shown = shortened(&value, fits);
        let cut = !fits(&shown);
        div().size_full().flex().items_center().justify_end().child(
            div()
                .min_w_0()
                .whitespace_nowrap()
                .when(cut, |path| path.truncate())
                .child(shown),
        )
    })
    .into_any_element()
}

/// `path` with as few of its middle folders as it takes to fit left out: `C:\Users\…\src\ui`.
/// Its drive, or its server, and its last folder always stay.
fn shortened(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('\\').collect();
    let root = if path.starts_with(r"\\") { 3 } else { 1 };
    let mut shown = path.to_owned();
    for kept in (root + 1..parts.len()).rev() {
        let head = root.max(kept / 2);
        let tail = parts.len() - (kept - head);
        shown = [&parts[..head], &["…"], &parts[tail..]].concat().join(r"\");
        if fits(&shown) {
            break;
        }
    }
    shown
}

/// What the clip is. Files copied are told apart from folders as found on the disk.
fn label(details: &Details) -> &'static str {
    match details.clip.kind {
        Kind::Text => "Text",
        Kind::Link => "Link",
        Kind::Code => "Code",
        Kind::Color => "Color",
        Kind::Image => "Image",
        Kind::Files => files_label(&details.files),
    }
}

fn files_label(files: &[CopiedFile]) -> &'static str {
    let folders = files
        .iter()
        .filter(|file| matches!(file.found, Found::Folder))
        .count();
    match (files.len(), folders) {
        (1, 1) => "Folder",
        (1, _) => "File",
        (_, 0) => "Files",
        (all, folders) if folders == all => "Folders",
        _ => "Files and folders",
    }
}

/// The local date and time: "Dec 14, 2026 at 14:32".
fn copied_on(at: i64) -> String {
    Timestamp::from_millisecond(at)
        .map(|at| {
            at.to_zoned(TimeZone::system())
                .strftime("%b %-d, %Y at %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// A size in bytes, in the largest unit under a thousand: "840 B", "12.4 KB", "3.1 MB".
fn bytes(size: usize) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if size < 1000 {
        return format!("{size} B");
    }
    let mut value = size as f64 / 1000.;
    let mut unit = 0;
    while value >= 1000. && unit + 1 < UNITS.len() {
        value /= 1000.;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_shows_without_its_scheme() {
        assert_eq!(
            shown_link("https://x.com/zed/status/1?s=20"),
            "x.com/zed/status/1?s=20"
        );
        assert_eq!(shown_link("http://GitHub.com/"), "GitHub.com");
        assert_eq!(shown_link("site.dev/docs/"), "site.dev/docs/");
    }

    #[test]
    fn files_are_told_apart_from_folders() {
        let item = |found| CopiedFile {
            path: PathBuf::new(),
            name: "a".into(),
            found,
        };
        assert_eq!(files_label(&[item(Found::Folder)]), "Folder");
        assert_eq!(files_label(&[item(Found::Gone)]), "File");
        assert_eq!(
            files_label(&[item(Found::File(1)), item(Found::Gone)]),
            "Files"
        );
        assert_eq!(
            files_label(&[item(Found::Folder), item(Found::Folder)]),
            "Folders"
        );
        assert_eq!(
            files_label(&[item(Found::Folder), item(Found::File(1))]),
            "Files and folders"
        );
    }

    #[test]
    fn a_long_path_is_cut_between_its_folders() {
        let within = |path, width| shortened(path, |shown| shown.chars().count() <= width);
        let path = r"C:\Users\me\projects\mimiq\src";
        assert_eq!(within(path, 40), path);
        assert_eq!(within(path, 29), r"C:\Users\…\projects\mimiq\src");
        assert_eq!(within(path, 20), r"C:\Users\…\mimiq\src");
        assert_eq!(within(path, 12), r"C:\…\src");
        assert_eq!(within(path, 2), r"C:\…\src");
        assert_eq!(within(r"C:\projects", 2), r"C:\projects");
        assert_eq!(within(r"\\nas\media\films\old", 14), r"\\nas\…\old");
    }

    #[test]
    fn sizes_read_in_the_largest_unit_under_a_thousand() {
        assert_eq!(bytes(840), "840 B");
        assert_eq!(bytes(12_400), "12.4 KB");
        assert_eq!(bytes(3_100_000), "3.1 MB");
    }
}
