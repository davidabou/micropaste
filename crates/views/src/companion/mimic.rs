//! Mimicry: the companion takes after what it sees copied. A color, it takes on; code, its eyes
//! turn into `< >`; an image, they frame it in a flash; a heart, they become hearts.

use gpui::{Hsla, Rgba, SpringConfig, rgb};
use state::Kind;
use ui::Spring;

use super::eye_shapes::EyeShape;
use super::motion;

/// Past this many bytes, a text is heavy to swallow.
const HEAVY: usize = 2000;
/// How long a copied color stays on the body.
const COLOR_FOR: f32 = 2400.;
/// The relative luminance past which black shows better than white on a color.
const EQUAL_CONTRAST: f32 = 0.179;

const RED: u32 = 0xff4d6d;
const PINK: u32 = 0xff7eb6;
const ORANGE: u32 = 0xff9f43;
const YELLOW: u32 = 0xffd43b;
const GREEN: u32 = 0x51cf66;
const BLUE: u32 = 0x4dabf7;
const LIGHT_BLUE: u32 = 0x99e9f2;
const PURPLE: u32 = 0xb197fc;
const BROWN: u32 = 0xb07d62;
const GREY: u32 = 0xadb5bd;

/// Each heart, with its color when it is not the eyes' own or lost on the body.
const HEARTS: [(char, Option<u32>); 27] = [
    ('❤', Some(RED)),
    ('♥', Some(RED)),
    ('❣', Some(RED)),
    ('😍', Some(RED)),
    ('🥰', Some(RED)),
    ('😻', Some(RED)),
    ('💓', Some(PINK)),
    ('💕', Some(PINK)),
    ('💖', Some(PINK)),
    ('💗', Some(PINK)),
    ('💘', Some(PINK)),
    ('💝', Some(PINK)),
    ('💞', Some(PINK)),
    ('💟', Some(PINK)),
    ('🩷', Some(PINK)),
    ('🧡', Some(ORANGE)),
    ('💛', Some(YELLOW)),
    ('💚', Some(GREEN)),
    ('💙', Some(BLUE)),
    ('🩵', Some(LIGHT_BLUE)),
    ('💜', Some(PURPLE)),
    ('🤎', Some(BROWN)),
    ('🩶', Some(GREY)),
    ('♡', None),
    ('🖤', None),
    ('🤍', None),
    ('🫶', None),
];
/// Joins the parts of some emoji, or asks for their colored form: no part of a heart.
const EMOJI_GLUE: [char; 2] = ['\u{200d}', '\u{fe0f}'];

/// How the companion takes after a clip it sees copied.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mimic {
    /// Nothing to take after: a smile.
    Smile,
    /// A smile, the body taking on the color.
    Color(Hsla),
    /// `< >` eyes.
    Code,
    /// Square eyes, in a flash.
    Image,
    /// Heart eyes, in the heart's color when it has one.
    Heart(Option<Hsla>),
}

impl Mimic {
    pub fn of(kind: Kind, content: &str) -> Self {
        match kind {
            Kind::Color => Kind::color(content).map_or(Self::Smile, |hex| Self::Color(color(hex))),
            Kind::Code => Self::Code,
            Kind::Image => Self::Image,
            Kind::Text => heart(content).map_or(Self::Smile, Self::Heart),
            _ => Self::Smile,
        }
    }

    /// The left eye's shape and the right one's.
    pub fn eyes(self) -> [EyeShape; 2] {
        match self {
            Self::Smile | Self::Color(_) => [EyeShape::Arch; 2],
            Self::Code => [EyeShape::AngleLeft, EyeShape::AngleRight],
            Self::Image => [EyeShape::Square; 2],
            Self::Heart(_) => [EyeShape::Heart; 2],
        }
    }

    /// Whether the eyes look the way they do when they smile.
    pub fn smiles(self) -> bool {
        self.eyes() == [EyeShape::Arch; 2]
    }

    /// Paints the companion as it takes after the clip, its eyes keeping their shape `ms`.
    pub fn paint(self, tint: &mut Tint, ms: f32) {
        match self {
            Self::Color(color) => tint.show(Paint::Body(color), COLOR_FOR),
            Self::Image => tint.flash(Paint::Inverted),
            Self::Heart(Some(color)) => tint.show(Paint::Eyes(color), ms),
            Self::Smile | Self::Code | Self::Heart(None) => {}
        }
    }
}

/// Whether a clip is a long text, which the companion swallows with effort.
pub fn is_heavy(kind: Kind, content: &str) -> bool {
    matches!(kind, Kind::Text | Kind::Code) && content.len() > HEAVY
}

/// A text of hearts only: the first one's color, if it has one.
fn heart(text: &str) -> Option<Option<Hsla>> {
    let text = text.trim();
    if text == "<3" {
        return Some(Some(color(RED)));
    }
    let mut hearts = text
        .chars()
        .filter(|c| !c.is_whitespace() && !EMOJI_GLUE.contains(c))
        .map(|c| {
            HEARTS
                .iter()
                .find(|(heart, _)| *heart == c)
                .map(|(_, hex)| *hex)
        });
    let first = hearts.next()??;
    hearts
        .all(|heart| heart.is_some())
        .then(|| first.map(color))
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// What a tint paints over the companion's own colors.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    /// The body takes the color, and the eyes the body's own where theirs would not show.
    Body(Hsla),
    Eyes(Hsla),
    /// The body and the eyes trade colors.
    Inverted,
}

/// Colors the companion takes on for a while.
pub struct Tint {
    pub paint: Paint,
    /// Seconds before it lets them go.
    left: f32,
    /// From 0 (its own colors) to 1 (the paint's).
    pub amount: Spring,
}

impl Tint {
    pub fn new() -> Self {
        Self {
            paint: Paint::Inverted,
            left: 0.,
            amount: Spring::new(0., motion::SLOW),
        }
    }

    /// Takes on `paint`, and slowly lets it go after `ms`.
    pub fn show(&mut self, paint: Paint, ms: f32) {
        self.paint = paint;
        self.left = ms / 1000.;
        self.amount.to_with(1., motion::LIST);
    }

    /// Takes on `paint` at once, and lets it go right away.
    pub fn flash(&mut self, paint: Paint) {
        self.paint = paint;
        self.left = 0.;
        self.amount.jump(1.);
        self.amount.to_with(0., motion::LIST);
    }

    pub fn fade(&mut self, config: SpringConfig) {
        self.left = 0.;
        self.amount.to_with(0., config);
    }

    pub fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.fade(motion::SLOW);
            }
        }
    }

    /// The body's and the eyes' colors, from their own. The body's paint fades out as it
    /// becomes the panel, where the content must stay readable.
    pub fn colors(&self, [body, eyes]: [Hsla; 2], panelness: f32) -> [Hsla; 2] {
        let amount = self.amount.value().clamp(0., 1.);
        let on_body = amount * (1. - panelness);
        let mix = |from: Hsla, to: Hsla, t: f32| from.blend(to.opacity(t));
        match self.paint {
            Paint::Body(color) => {
                let shown = if is_light(color) { body } else { eyes };
                [mix(body, color, on_body), mix(eyes, shown, on_body)]
            }
            Paint::Eyes(color) => [body, mix(eyes, color, amount)],
            Paint::Inverted => [mix(body, eyes, on_body), mix(eyes, body, on_body)],
        }
    }
}

/// Whether black shows better on `color` than white, by its relative luminance.
fn is_light(color: Hsla) -> bool {
    let Rgba { r, g, b, .. } = color.to_rgb();
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) > EQUAL_CONTRAST
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: u32 = 0x0a0a0a;
    const WHITE: u32 = 0xffffff;

    fn own() -> [Hsla; 2] {
        [color(BLACK), color(WHITE)]
    }

    fn close(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (a.to_rgb(), b.to_rgb());
        [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
            .iter()
            .all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn takes_after_each_kind() {
        assert_eq!(Mimic::of(Kind::Color, "#4dabf7"), Mimic::Color(color(BLUE)));
        assert_eq!(Mimic::of(Kind::Code, "fn main() {}"), Mimic::Code);
        assert_eq!(Mimic::of(Kind::Image, ""), Mimic::Image);
        assert_eq!(Mimic::of(Kind::Text, "hello"), Mimic::Smile);
        assert_eq!(Mimic::of(Kind::Link, "https://a.b"), Mimic::Smile);
    }

    #[test]
    fn hearts_take_their_color() {
        let heart = |text| Mimic::of(Kind::Text, text);
        assert_eq!(heart("❤️"), Mimic::Heart(Some(color(RED))));
        assert_eq!(heart(" 💙💙 "), Mimic::Heart(Some(color(BLUE))));
        assert_eq!(heart("💚❤"), Mimic::Heart(Some(color(GREEN))));
        assert_eq!(heart("<3"), Mimic::Heart(Some(color(RED))));
        assert_eq!(heart("🖤"), Mimic::Heart(None));
        assert_eq!(heart("❤️ you"), Mimic::Smile);
        assert_eq!(heart("❤️‍🔥"), Mimic::Smile);
        assert_eq!(heart(""), Mimic::Smile);
    }

    #[test]
    fn long_texts_are_heavy() {
        let long = "a".repeat(HEAVY + 1);
        assert!(is_heavy(Kind::Text, &long));
        assert!(is_heavy(Kind::Code, &long));
        assert!(!is_heavy(Kind::Link, &long));
        assert!(!is_heavy(Kind::Text, "a"));
    }

    #[test]
    fn eyes_show_on_a_painted_body() {
        let mut tint = Tint::new();
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(BLACK)) && close(eyes, color(WHITE)));

        tint.show(Paint::Body(color(YELLOW)), 1000.);
        tint.amount.jump(1.);
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(YELLOW)) && close(eyes, color(BLACK)));

        tint.show(Paint::Body(color(0x1c3d8f)), 1000.);
        let [_, eyes] = tint.colors(own(), 0.);
        assert!(close(eyes, color(WHITE)));
    }

    #[test]
    fn the_panel_keeps_its_own_body() {
        let mut tint = Tint::new();
        tint.flash(Paint::Inverted);
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(WHITE)) && close(eyes, color(BLACK)));
        let [body, eyes] = tint.colors(own(), 1.);
        assert!(close(body, color(BLACK)) && close(eyes, color(WHITE)));
    }

    #[test]
    fn lets_go_after_a_while() {
        let mut tint = Tint::new();
        tint.show(Paint::Eyes(color(RED)), 100.);
        for _ in 0..240 {
            tint.step(1. / 240.);
            tint.amount.step(1. / 240.);
        }
        assert_eq!(tint.amount.target(), 0.);
    }
}
