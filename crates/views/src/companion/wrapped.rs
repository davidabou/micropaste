//! Mimiq Wrapped, the year in review: the companion comes to the middle of the panel and tells
//! it slide by slide, its eyes playing each one. A click goes on, or back on the left side.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, Image, ImageFormat, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, px, relative, rgb, rgba,
};
use jiff::Zoned;
use jiff::civil::Date;
use sound::{Sound, play};
use state::{Clip, Clips, Kind, Wrapped, WrappedApp};
use ui::{ActiveTheme, IconName, icon};

use super::eye_shapes::EyeShape;
use super::mimic::Paint;
use super::rig::{Geometry, Reveal, Rig};
use super::{Companion, Mode, motion, panel, wrapped_card};

// The eyes on stage: how far down the panel, how far from its middle, and their radius.
const STAGE: [f32; 3] = [112., 34., 23.];
/// Smaller and higher, over the summary.
const SUMMARY_STAGE: [f32; 3] = [74., 21., 14.];
/// How far they look around there, in pixels.
pub const STAGE_LOOK: f32 = 6.;
const CONTENT_TOP: f32 = 172.;
const SUMMARY_TOP: f32 = 112.;

// A slide comes in piece by piece, then its numbers and bars grow.
/// From the tray, the panel grows first.
const AFTER_OPENING: f32 = 320.;
const PIECES_AT: [f32; 3] = [60., 150., 260.];
const GROWS_AT: f32 = 240.;
const PIECE_FROM: f32 = 14.;
const PLAYS_AT: f32 = 110.;
const EYE_KICK: f32 = 3.;
/// A tint held for as long as its slide: turning it lets it go.
const WHILE_SHOWN: f32 = f32::INFINITY;

const GLOW: f32 = 0.34;
const GLOW_HEIGHT: f32 = 0.75;
const PADDING: f32 = 22.;
const PROGRESS_TOP: f32 = 12.;
const PROGRESS_INSET: f32 = 16.;
const PROGRESS_HEIGHT: f32 = 3.;
const PROGRESS_GAP: f32 = 4.;
const CLOSE_TOP: f32 = 22.;
const CLOSE_RIGHT: f32 = 10.;
/// Clicked on this share of the panel, on the left, it goes back.
const BACK_SIDE: f32 = 0.3;

const LABEL_SIZE: f32 = 14.;
const HERO_SIZE: f32 = 54.;
const NAME_SIZE: f32 = 30.;
const NOTE_SIZE: f32 = 12.5;
const APP_ICON: f32 = 40.;
const SMALL_ICON: f32 = 16.;
const BARS_GAP: f32 = 8.;
const BAR_HEIGHT: f32 = 6.;
const BAR_LABEL: f32 = 92.;
const BAR_COUNT: f32 = 44.;
const SHOWN_KINDS: usize = 5;
const HOURS_HEIGHT: f32 = 64.;
const HOUR_GAP: f32 = 3.;
const HOUR_MIN: f32 = 3.;
const HOUR_RADIUS: f32 = 2.;
const CLIP_MAX_HEIGHT: f32 = 66.;
const THUMBNAIL: f32 = 56.;
const MOST_USED_RADIUS: f32 = 12.;
const MOST_USED_GAP: f32 = 10.;
const SWATCH: f32 = 44.;
const BUTTON_HEIGHT: f32 = 32.;
const BUTTON_PADDING: f32 = 14.;
const BUTTON_ICON: f32 = 13.;
const COPIED_FOR: Duration = Duration::from_millis(1600);

/// The hours it sleeps through, when yours are its rush hour.
const NIGHT: [std::ops::Range<usize>; 2] = [0..6, 23..24];
const LOVE: u32 = 0xff4d6d;
const CARD_GLOWS: [u32; 2] = [0x7c5cff, 0xff5c8a];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slide {
    Intro,
    Copies,
    App,
    Kinds,
    Hours,
    MostUsed,
    Colors,
    Secrets,
    Summary,
}

impl Slide {
    /// Those the year has something to say on.
    fn of(wrapped: &Wrapped) -> Vec<Self> {
        if wrapped.copies == 0 {
            return vec![Self::Intro];
        }
        [
            (Self::Intro, true),
            (Self::Copies, true),
            (Self::App, !wrapped.apps.is_empty()),
            (Self::Kinds, true),
            (Self::Hours, true),
            (Self::MostUsed, wrapped.most_used.is_some()),
            (Self::Colors, !wrapped.colors.is_empty()),
            (Self::Secrets, wrapped.ignored > 0),
            (Self::Summary, true),
        ]
        .into_iter()
        .filter_map(|(slide, shown)| shown.then_some(slide))
        .collect()
    }

    fn glow(self) -> u32 {
        match self {
            Self::Intro => 0x7c5cff,
            Self::Copies => 0x4dabf7,
            Self::App => 0x20c997,
            Self::Kinds => 0xff9f43,
            Self::Hours => 0x5c7cfa,
            Self::MostUsed => LOVE,
            Self::Colors => 0xf06595,
            Self::Secrets => 0x495057,
            Self::Summary => 0x7c5cff,
        }
    }

    fn stage(self) -> [f32; 3] {
        if self == Self::Summary {
            SUMMARY_STAGE
        } else {
            STAGE
        }
    }

    fn eyes(self, wrapped: &Wrapped) -> [EyeShape; 2] {
        let both = match self {
            Self::Intro if wrapped.copies == 0 => EyeShape::Sleepy,
            Self::Intro | Self::App | Self::Colors | Self::Summary => EyeShape::Arch,
            Self::Copies => EyeShape::Circle,
            Self::Kinds => match wrapped.kinds.first() {
                Some((Kind::Code, _)) => return [EyeShape::AngleLeft, EyeShape::AngleRight],
                Some((Kind::Image, _)) => EyeShape::Square,
                _ => EyeShape::Arch,
            },
            Self::Hours if at_night(wrapped) => EyeShape::Sleepy,
            Self::Hours => EyeShape::Circle,
            Self::MostUsed => EyeShape::Heart,
            Self::Secrets => EyeShape::Closed,
        };
        [both; 2]
    }
}

fn at_night(wrapped: &Wrapped) -> bool {
    wrapped
        .rush_hour()
        .is_some_and(|hour| NIGHT.iter().any(|night| night.contains(&hour)))
}

pub struct Show {
    wrapped: Wrapped,
    slides: Vec<Slide>,
    at: usize,
    /// The glow of the slide before, that the one shown takes over from.
    glow_from: u32,
    /// When the summary was copied as an image.
    copied: Option<Instant>,
    /// On its way out.
    pub closing: bool,
}

impl Show {
    fn slide(&self) -> Slide {
        self.slides[self.at]
    }
}

/// December and January: the panel then offers it.
pub fn in_season() -> bool {
    matches!(Zoned::now().month(), 12 | 1)
}

/// The list's opacity as the show comes over it.
pub fn list_opacity(rig: &Rig) -> f32 {
    (1. - rig.wrapped.value()).clamp(0., 1.)
}

impl Companion {
    /// Opens the panel if it is closed, and starts the show.
    pub fn open_wrapped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.wrapped_open() {
            return;
        }
        let opening = self.mode != Mode::Open;
        if opening {
            self.open(window, cx);
            // The list waits under the show: it is there at once, rather than step by step.
            self.timeline.interrupt();
            let rig = &mut self.rig;
            for reveal in [&mut rig.header, &mut rig.search, &mut rig.footer]
                .into_iter()
                .chain(&mut rig.rows)
            {
                reveal.show();
            }
        }
        self.close_menu();
        self.details = None;
        self.rig.page.jump(0.);
        let wrapped = self.clips.update(cx, |clips, cx| clips.wrapped(cx));
        let slides = Slide::of(&wrapped);
        self.wrapped = Some(Show {
            glow_from: slides[0].glow(),
            wrapped,
            slides,
            at: 0,
            copied: None,
            closing: false,
        });
        self.rig.wrapped.to(1.);
        self.play_slide(if opening { AFTER_OPENING } else { 0. });
    }

    pub(super) fn wrapped_open(&self) -> bool {
        self.wrapped.as_ref().is_some_and(|show| !show.closing)
    }

    /// Back to the list.
    fn close_wrapped(&mut self) {
        if !self.wrapped_open() {
            return;
        }
        self.leave_wrapped();
        self.timeline.interrupt();
        self.neutral();
        play(Sound::Collapse);
    }

    /// Lets the show fade out, over the list or the closing panel.
    pub(super) fn leave_wrapped(&mut self) {
        if let Some(show) = &mut self.wrapped {
            show.closing = true;
            self.rig.wrapped.to(0.);
            self.rig.tint.fade(motion::FAST);
        }
    }

    /// Where the eyes rest in the panel, and their radius: in its header, or on stage.
    pub(super) fn panel_eyes(&self) -> ([[f32; 2]; 2], f32) {
        let geometry = &self.rig.geometry;
        match &self.wrapped {
            Some(show) if !show.closing => on_stage(show.slide().stage(), geometry),
            _ => (geometry.panel_eyes, geometry.panel_eye_radius),
        }
    }

    fn turn_slide(&mut self, forward: bool) {
        let Some(show) = self.wrapped.as_mut().filter(|show| !show.closing) else {
            return;
        };
        let to = if forward {
            (show.at + 1).min(show.slides.len() - 1)
        } else {
            show.at.saturating_sub(1)
        };
        self.go_to_slide(to);
    }

    fn go_to_slide(&mut self, to: usize) {
        let Some(show) = &mut self.wrapped else {
            return;
        };
        if to == show.at {
            return;
        }
        show.glow_from = show.slide().glow();
        show.at = to;
        self.play_slide(0.);
    }

    /// Brings in the slide shown, after `delay` ms, and plays it with the eyes.
    fn play_slide(&mut self, delay: f32) {
        let Some(show) = &self.wrapped else {
            return;
        };
        let slide = show.slide();
        let eyes = slide.eyes(&show.wrapped);
        let paint = match slide {
            Slide::MostUsed => Some(rgb(LOVE).into()),
            Slide::Colors => show.wrapped.colors.first().map(|hex| rgba(*hex).into()),
            _ => None,
        };
        self.timeline.interrupt();
        self.rig.tint.fade(motion::FAST);
        self.neutral();
        for piece in &mut self.rig.pieces {
            piece.reset(PIECE_FROM);
        }
        self.rig.grow.jump(0.);
        for (i, at) in PIECES_AT.into_iter().enumerate() {
            self.timeline
                .cue(delay + at, move |rig| rig.pieces[i].show());
        }
        self.timeline
            .cue(delay + GROWS_AT, |rig| rig.grow.to_with(1., motion::COUNT));
        self.timeline.cue(delay + PLAYS_AT, move |rig| {
            play(match slide {
                Slide::Intro => Sound::Chime,
                Slide::MostUsed => Sound::Twinkle,
                Slide::Secrets => Sound::Shh,
                Slide::Summary => Sound::Star,
                _ => Sound::Select,
            });
            for (eye, shape) in rig.eyes.iter_mut().zip(eyes) {
                eye.set_shape(shape, motion::POP);
                eye.scale_y.kick(EYE_KICK);
            }
            rig.eye_scale.kick(EYE_KICK);
            if let Some(color) = paint {
                rig.tint.show(Paint::Eyes(color), WHILE_SHOWN);
            }
        });
    }

    /// Copies the summary as an image to share.
    fn copy_card(&mut self, cx: &mut Context<Self>) {
        let Some(show) = &self.wrapped else {
            return;
        };
        let svg = wrapped_card::svg(&show.wrapped, &cx.theme().colors, CARD_GLOWS);
        cx.spawn(async move |this, cx| {
            let png = cx
                .background_executor()
                .spawn(async move { state::draw_svg(&svg, &ui::OUTFIT) })
                .await;
            let Some(png) = png else {
                eprintln!("mimiq: the year could not be drawn as an image");
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.clips.update(cx, |clips, cx| clips.copy_image(png, cx));
                if let Some(show) = &mut this.wrapped {
                    show.copied = Some(Instant::now());
                }
            });
        })
        .detach();
    }

    /// The keys while the show is on: none reaches the list nor the search field under it.
    pub(super) fn wrapped_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.close_wrapped(),
            "right" | "enter" | "space" => self.turn_slide(true),
            "left" | "backspace" => self.turn_slide(false),
            _ => {}
        }
        cx.stop_propagation();
    }
}

fn on_stage([down, apart, radius]: [f32; 3], geometry: &Geometry) -> ([[f32; 2]; 2], f32) {
    let [width, height] = geometry.panel;
    (
        [-1., 1.].map(|side| [side * apart - width / 2., down - height]),
        radius,
    )
}

/// The show over the list, in the panel's content.
pub fn render(show: &Show, rig: &Rig, cx: &Context<Companion>) -> impl IntoElement + use<> {
    let colors = cx.theme().colors;
    let slide = show.slide();
    let grown = rig.grow.value().clamp(0., 1.);
    let turned = rig.pieces[0].opacity.value().clamp(0., 1.);
    let color = |hex: u32| Hsla::from(rgb(hex));
    let glow = color(show.glow_from).blend(color(slide.glow()).opacity(turned));
    let radius = px(rig.geometry.panel_radius - panel::BORDER);
    let width = rig.geometry.panel[0];
    let left = rig.geometry.anchor[0] + rig.shift[0].value() - width;

    let progress = div()
        .absolute()
        .top(px(PROGRESS_TOP))
        .left(px(PROGRESS_INSET))
        .right(px(PROGRESS_INSET))
        .flex()
        .gap(px(PROGRESS_GAP))
        .children((0..show.slides.len()).map(|i| {
            div()
                .flex_1()
                .h(px(PROGRESS_HEIGHT))
                .rounded_full()
                .bg(if i <= show.at {
                    colors.text
                } else {
                    colors.chip_active
                })
        }));
    let close = div()
        .id("wrapped-close")
        .absolute()
        .top(px(CLOSE_TOP))
        .right(px(CLOSE_RIGHT))
        .size(px(panel::COG))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|close| close.bg(colors.chip_hover))
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.close_wrapped();
        }))
        .child(icon(IconName::Xmark, colors.text_muted).size(px(panel::COG_ICON)));

    let top = if slide == Slide::Summary {
        SUMMARY_TOP
    } else {
        CONTENT_TOP
    };
    let pieces = pieces(show, grown, glow, cx);
    let content = div()
        .absolute()
        .top(px(top))
        .left(px(PADDING))
        .right(px(PADDING))
        .bottom(px(PADDING))
        .flex()
        .flex_col()
        .items_center()
        .children(
            pieces
                .into_iter()
                .zip(&rig.pieces)
                .map(|(piece, reveal)| shown(piece, reveal)),
        );

    div()
        .id("wrapped")
        .absolute()
        .inset_0()
        .rounded(radius)
        .overflow_hidden()
        .opacity(rig.wrapped.value().clamp(0., 1.))
        .bg(colors.body)
        .text_color(colors.text)
        .when(!show.closing, |page| {
            page.occlude()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, _| {
                    let across = (f32::from(event.position().x) - left) / width;
                    this.turn_slide(across > BACK_SIDE);
                }))
        })
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(relative(GLOW_HEIGHT))
                .rounded_t(radius)
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(glow.opacity(GLOW), 0.),
                    linear_color_stop(glow.opacity(0.), 1.),
                )),
        )
        .child(content)
        .child(progress)
        .child(close)
}

fn shown(piece: AnyElement, reveal: &Reveal) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .relative()
        .top(px(reveal.offset.value()))
        .opacity(reveal.opacity.value().clamp(0., 1.))
        .child(piece)
}

/// A slide's three pieces, from top to bottom: what it is about, the figure, and more on it.
fn pieces(show: &Show, grown: f32, accent: Hsla, cx: &Context<Companion>) -> [AnyElement; 3] {
    let colors = cx.theme().colors;
    let wrapped = &show.wrapped;
    let count = |total: usize| (total as f32 * grown).round() as usize;
    let label = |text: &'static str| {
        div()
            .text_size(px(LABEL_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text.opacity(0.7))
            .child(text)
            .into_any_element()
    };
    let note = |text: String| {
        div()
            .pt_2()
            .text_center()
            .text_size(px(NOTE_SIZE))
            .text_color(colors.text.opacity(0.7))
            .child(text)
            .into_any_element()
    };
    match show.slide() {
        Slide::Intro => [
            label("Mimiq Wrapped"),
            hero(wrapped.year.to_string()),
            note(intro(wrapped)),
        ],
        Slide::Copies => [
            label("You copied"),
            hero(grouped(count(wrapped.copies))),
            note(copies_note(wrapped)),
        ],
        Slide::App => {
            let first = &wrapped.apps[0];
            [
                label("Your favorite spot"),
                div()
                    .pt_3()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(app_icon(first, APP_ICON))
                    .child(name(first.name.clone()))
                    .into_any_element(),
                bars(
                    wrapped.apps.iter().map(|app| (bar_app(app), app.copies)),
                    wrapped.copies,
                    grown,
                    accent,
                    &colors,
                ),
            ]
        }
        Slide::Kinds => [
            label("What you copy the most"),
            hero_name(kind_label(wrapped.kinds[0].0)),
            bars(
                wrapped
                    .kinds
                    .iter()
                    .take(SHOWN_KINDS)
                    .map(|(kind, copies)| {
                        (div().child(kind_label(*kind)).into_any_element(), *copies)
                    }),
                wrapped.copies,
                grown,
                accent,
                &colors,
            ),
        ],
        Slide::Hours => {
            let rush = wrapped.rush_hour().unwrap_or_default();
            [
                label(if at_night(wrapped) {
                    "Your rush hour. Go to bed"
                } else {
                    "Your rush hour"
                }),
                hero(hour_label(rush)),
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(hours(wrapped, rush, grown, accent, &colors))
                    .children(wrapped.busiest_day.map(|day| note(busiest(day))))
                    .into_any_element(),
            ]
        }
        Slide::MostUsed => {
            let Some((clip, uses)) = &wrapped.most_used else {
                return [(); 3].map(|()| div().into_any_element());
            };
            [
                label("You could not do without"),
                most_used(&Clips::global(cx).read(cx).with_preview(clip), &colors),
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(name(format!("{} times", grouped(count(*uses)))))
                    .into_any_element(),
            ]
        }
        Slide::Colors => [
            label("Your colors"),
            div()
                .pt_5()
                .flex()
                .gap_2()
                .children(wrapped.colors.iter().map(|hex| {
                    let swatch = div()
                        .size(px(SWATCH))
                        .rounded_full()
                        .border_1()
                        .border_color(colors.tile_border);
                    panel::swatch(swatch, rgba(*hex).into(), SWATCH / 2., &colors)
                }))
                .into_any_element(),
            note(match wrapped.colors.as_slice() {
                [only] => format!("Only {}, all year.", hex_label(*only)),
                [first, ..] => format!("{} above all.", hex_label(*first)),
                [] => String::new(),
            }),
        ],
        Slide::Secrets => [
            label("I closed my eyes"),
            hero(match wrapped.ignored {
                1 => "Once".to_owned(),
                ignored => format!("{}×", grouped(count(ignored))),
            }),
            note("Passwords went by. I saw nothing.".to_owned()),
        ],
        Slide::Summary => [
            label("That was your year"),
            summary(wrapped, &colors),
            actions(show, cx),
        ],
    }
}

fn hero(text: String) -> AnyElement {
    div()
        .text_size(px(HERO_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(text)
        .into_any_element()
}

fn hero_name(text: impl Into<SharedString>) -> AnyElement {
    div().pt_2().child(name(text)).into_any_element()
}

fn name(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(NAME_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

fn intro(wrapped: &Wrapped) -> String {
    if wrapped.copies == 0 {
        return "Nothing to look back on yet. Copy a few things, then come back.".to_owned();
    }
    let over = Zoned::now().year() > wrapped.year || Zoned::now().month() == 12;
    let what = if over {
        "Your year in copies."
    } else {
        "Your year in copies, so far."
    };
    // Installed along the way, or an older history was cleared.
    let since = wrapped
        .first_day
        .filter(|day| day.day_of_year() > 7)
        .map(|day| format!(" I have been counting since {}.", day_label(day)))
        .unwrap_or_default();
    format!("{what}{since} Click to go on.")
}

fn copies_note(wrapped: &Wrapped) -> String {
    let per_day = match wrapped.per_day {
        1 => "About one a day.".to_owned(),
        per_day => format!("About {} a day.", grouped(per_day)),
    };
    match wrapped.pastes {
        0 => per_day,
        1 => format!("{per_day} And I pasted one for you."),
        pastes => format!("{per_day} And I pasted {} for you.", grouped(pastes)),
    }
}

fn busiest((day, copies): (Date, usize)) -> String {
    let copies = match copies {
        1 => "1 copy".to_owned(),
        copies => format!("{} copies", grouped(copies)),
    };
    format!(
        "Busiest day: {}, {}, with {copies}.",
        day.strftime("%A"),
        day_label(day)
    )
}

fn app_icon(app: &WrappedApp, size: f32) -> Option<impl IntoElement + use<>> {
    let png = app.icon.as_ref()?;
    Some(
        img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
            .flex_none()
            .size(px(size))
            .object_fit(ObjectFit::Contain),
    )
}

fn bar_app(app: &WrappedApp) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_1()
        .children(app_icon(app, SMALL_ICON))
        .child(div().min_w_0().truncate().child(app.name.clone()))
        .into_any_element()
}

/// Rows of a label, a bar as long as its share of the first one, and a count.
fn bars(
    rows: impl Iterator<Item = (AnyElement, usize)>,
    total: usize,
    grown: f32,
    accent: Hsla,
    colors: &ui::Colors,
) -> AnyElement {
    let mut most = 0;
    div()
        .w_full()
        .pt_5()
        .flex()
        .flex_col()
        .gap(px(BARS_GAP))
        .text_size(px(NOTE_SIZE))
        .children(rows.map(|(label, copies)| {
            most = most.max(copies);
            let share = copies as f32 / most.max(1) as f32;
            let percent = (copies as f32 / total.max(1) as f32 * 100.).round();
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_none().w(px(BAR_LABEL)).child(label))
                .child(
                    div().flex_1().h(px(BAR_HEIGHT)).child(
                        div()
                            .h_full()
                            .w(relative(share * grown))
                            .min_w(px(BAR_HEIGHT))
                            .rounded_full()
                            .bg(accent),
                    ),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(BAR_COUNT))
                        .text_right()
                        .text_color(colors.text.opacity(0.7))
                        .child(if percent < 1. {
                            "<1%".to_owned()
                        } else {
                            format!("{percent}%")
                        }),
                )
        }))
        .into_any_element()
}

fn hours(
    wrapped: &Wrapped,
    rush: usize,
    grown: f32,
    accent: Hsla,
    colors: &ui::Colors,
) -> impl IntoElement + use<> {
    let most = wrapped.hours[rush].max(1) as f32;
    div()
        .w_full()
        .h(px(HOURS_HEIGHT))
        .flex()
        .items_end()
        .gap(px(HOUR_GAP))
        .children(wrapped.hours.iter().enumerate().map(|(hour, copies)| {
            let height = *copies as f32 / most * HOURS_HEIGHT * grown;
            div()
                .flex_1()
                .h(px(height.max(HOUR_MIN)))
                .rounded(px(HOUR_RADIUS))
                .bg(if hour == rush {
                    accent
                } else {
                    colors.chip_active
                })
        }))
}

fn most_used(clip: &Clip, colors: &ui::Colors) -> AnyElement {
    let thumbnail = clip.image.as_ref().map(|image| {
        img(Arc::new(Image::from_bytes(
            ImageFormat::Png,
            image.thumbnail.to_vec(),
        )))
        .size(px(THUMBNAIL))
        .rounded(px(panel::TILE_RADIUS))
        .object_fit(ObjectFit::Cover)
    });
    let is_image = thumbnail.is_some();
    div()
        .my_3()
        .max_w_full()
        .max_h(px(CLIP_MAX_HEIGHT))
        .p_2()
        .overflow_hidden()
        .rounded(px(MOST_USED_RADIUS))
        .bg(colors.tile)
        .border_1()
        .border_color(colors.tile_border)
        .text_size(px(LABEL_SIZE))
        .when(is_image, |tile| tile.max_h_full().p_1())
        .children(thumbnail)
        .when(!is_image, |tile| {
            tile.pr_3()
                .flex()
                .items_center()
                .gap(px(MOST_USED_GAP))
                .child(panel::clip_tile(clip, colors))
                .child(div().min_w_0().truncate().child(panel::name(clip)))
        })
        .into_any_element()
}

fn summary(wrapped: &Wrapped, colors: &ui::Colors) -> AnyElement {
    let rows = [
        ("Copies", Some(grouped(wrapped.copies))),
        (
            "Pastes",
            (wrapped.pastes > 0).then(|| grouped(wrapped.pastes)),
        ),
        (
            "Mostly from",
            wrapped.apps.first().map(|app| app.name.clone()),
        ),
        (
            "Mostly",
            wrapped
                .kinds
                .first()
                .map(|(kind, _)| kind_label(*kind).to_owned()),
        ),
        ("Rush hour", wrapped.rush_hour().map(hour_label)),
        (
            "Busiest day",
            wrapped.busiest_day.map(|(day, _)| day_label(day)),
        ),
    ];
    div()
        .w_full()
        .mt_3()
        .rounded(px(panel::TILE_RADIUS))
        .bg(colors.tile)
        .border_1()
        .border_color(colors.tile_border)
        .px_3()
        .py_1()
        .text_size(px(NOTE_SIZE))
        .children(
            rows.into_iter()
                .filter_map(|(label, value)| Some((label, value?)))
                .map(|(label, value)| {
                    div()
                        .py_1()
                        .flex()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_none()
                                .text_color(colors.text.opacity(0.7))
                                .child(label),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(value),
                        )
                }),
        )
        .into_any_element()
}

fn actions(show: &Show, cx: &Context<Companion>) -> AnyElement {
    let colors = cx.theme().colors;
    let copied = show.copied.is_some_and(|at| at.elapsed() < COPIED_FOR);
    let button = |id: &'static str, text: Hsla, background: Hsla, hover: Hsla| {
        div()
            .id(id)
            .h(px(BUTTON_HEIGHT))
            .px(px(BUTTON_PADDING))
            .flex()
            .items_center()
            .gap_1()
            .rounded_full()
            .cursor_pointer()
            .text_size(px(NOTE_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text)
            .bg(background)
            .hover(move |button| button.bg(hover))
    };
    let (glyph, label) = if copied {
        (IconName::Check, "Copied")
    } else {
        (IconName::Copy, "Copy as image")
    };
    div()
        .pt_4()
        .flex()
        .gap_2()
        .child(
            button(
                "wrapped-copy",
                colors.control_on_text,
                colors.control_on,
                colors.control_on.opacity(0.9),
            )
            .child(icon(glyph, colors.control_on_text).size(px(BUTTON_ICON)))
            .child(label)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.copy_card(cx);
            })),
        )
        .child(
            button(
                "wrapped-again",
                colors.text,
                colors.control,
                colors.control_hover,
            )
            .child("Watch again")
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.go_to_slide(0);
            })),
        )
        .into_any_element()
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "Text",
        Kind::Link => "Links",
        Kind::Color => "Colors",
        Kind::Code => "Code",
        Kind::Image => "Images",
        Kind::Files => "Files",
    }
}

pub fn hour_label(hour: usize) -> String {
    format!("{hour}:00")
}

fn day_label(day: Date) -> String {
    day.strftime("%b %-d").to_string()
}

/// As it is usually written, without its alpha when it is opaque.
fn hex_label(color: u32) -> String {
    if color & 0xff == 0xff {
        format!("#{:06X}", color >> 8)
    } else {
        format!("#{color:08X}")
    }
}

/// `12480` as `12,480`.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year() -> Wrapped {
        Wrapped {
            year: 2026,
            copies: 0,
            pastes: 0,
            ignored: 0,
            first_day: None,
            per_day: 0,
            busiest_day: None,
            hours: [0; 24],
            kinds: Vec::new(),
            apps: Vec::new(),
            most_used: None,
            colors: Vec::new(),
        }
    }

    #[test]
    fn slides_without_anything_to_say_are_left_out() {
        assert_eq!(Slide::of(&year()), [Slide::Intro]);
        let mut hours = [0; 24];
        hours[9] = 2;
        let some = Wrapped {
            copies: 2,
            hours,
            kinds: vec![(Kind::Text, 2)],
            ..year()
        };
        assert_eq!(
            Slide::of(&some),
            [
                Slide::Intro,
                Slide::Copies,
                Slide::Kinds,
                Slide::Hours,
                Slide::Summary
            ]
        );
    }

    #[test]
    fn thousands_are_grouped() {
        for (number, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1,000"),
            (1234567, "1,234,567"),
        ] {
            assert_eq!(grouped(number), text);
        }
    }

    #[test]
    fn an_opaque_color_is_written_without_its_alpha() {
        assert_eq!(hex_label(0xff00aaff), "#FF00AA");
        assert_eq!(hex_label(0xff00aa80), "#FF00AA80");
    }
}
