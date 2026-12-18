//! Colors as CSS writes them: hex, `rgb()`, `hsl()`, `hwb()`, `oklab()` and `oklch()`.

/// `oklab()` and `oklch()` read 100% of a and b, or of chroma, as this.
const OK_PERCENT: f32 = 0.4;
/// Under this chroma, a color is a grey: its hue means nothing.
const GREY_BELOW: f32 = 0.000_5;

/// A color in sRGB, with its opacity.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    /// Red, green and blue, from 0 to 1.
    rgb: [f32; 3],
    /// From 0, transparent, to 1, opaque.
    alpha: f32,
}

impl Color {
    /// The color `text` holds, alone.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (rgb, alpha) = match text.strip_prefix('#') {
            Some(hex) => hex_color(hex)?,
            None if text.ends_with(')') => function(text)?,
            // Without its #, only six digits that mix letters and numbers: not "123456" nor
            // "facade".
            None => {
                let mixed = text.len() == 6
                    && text.chars().any(|c| c.is_ascii_digit())
                    && text.chars().any(|c| c.is_ascii_alphabetic());
                mixed.then(|| hex_color(text)).flatten()?
            }
        };
        Some(Self {
            rgb: rgb.map(|channel| channel.clamp(0., 1.)),
            alpha: alpha.clamp(0., 1.),
        })
    }

    /// As `0xRRGGBB`, its opacity left out.
    pub fn rgb(self) -> u32 {
        let [r, g, b] = self.bytes();
        (r << 16) | (g << 8) | b
    }

    /// As `0xRRGGBBAA`, with its opacity.
    pub fn rgba(self) -> u32 {
        (self.rgb() << 8) | byte(self.alpha)
    }

    /// The color in each notation it can be copied in: HEX, RGB, HSL and OKLCH.
    pub fn notations(self) -> [(&'static str, String); 4] {
        [
            ("HEX", self.hex()),
            ("RGB", self.css_rgb()),
            ("HSL", self.css_hsl()),
            ("OKLCH", self.css_oklch()),
        ]
    }

    fn bytes(self) -> [u32; 3] {
        self.rgb.map(byte)
    }

    /// `#7C5CFF`, or `#7C5CFF80` see-through.
    fn hex(self) -> String {
        let [r, g, b] = self.bytes();
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        if self.opaque() {
            hex
        } else {
            format!("{hex}{:02X}", byte(self.alpha))
        }
    }

    /// `rgb(124 92 255)`.
    fn css_rgb(self) -> String {
        let [r, g, b] = self.bytes();
        self.function("rgb", format!("{r} {g} {b}"))
    }

    /// `hsl(251.8 100% 68%)`.
    fn css_hsl(self) -> String {
        let [r, g, b] = self.rgb;
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let lightness = (max + min) / 2.;
        let spread = max - min;
        let (hue, saturation) = if spread < GREY_BELOW {
            (0., 0.)
        } else {
            let hue = if max == r {
                ((g - b) / spread).rem_euclid(6.)
            } else if max == g {
                (b - r) / spread + 2.
            } else {
                (r - g) / spread + 4.
            };
            (hue * 60., spread / (1. - (2. * lightness - 1.).abs()))
        };
        self.function(
            "hsl",
            format!(
                "{} {}% {}%",
                angle(hue, 1),
                number(saturation * 100., 1),
                number(lightness * 100., 1)
            ),
        )
    }

    /// `oklch(0.628 0.2577 29.23)`, after Björn Ottosson's sRGB to Oklab.
    fn css_oklch(self) -> String {
        let [r, g, b] = self.rgb.map(|channel| f64::from(linear(channel)));
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        let lightness = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
        let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
        let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
        let chroma = a.hypot(b) as f32;
        let hue = if chroma < GREY_BELOW {
            0.
        } else {
            b.atan2(a).to_degrees() as f32
        };
        self.function(
            "oklch",
            format!(
                "{} {} {}",
                number(lightness as f32, 4),
                number(chroma, 4),
                angle(hue, 2)
            ),
        )
    }

    /// `name(channels)`, and its opacity after a slash when it is see-through.
    fn function(self, name: &str, channels: String) -> String {
        if self.opaque() {
            format!("{name}({channels})")
        } else {
            format!("{name}({channels} / {}%)", (self.alpha * 100.).round())
        }
    }

    fn opaque(self) -> bool {
        byte(self.alpha) == 255
    }
}

/// From 0 to 1, as 0 to 255.
fn byte(value: f32) -> u32 {
    (value * 255.).round() as u32
}

/// `value` with up to `decimals` decimals, without trailing zeros: `30`, `0.7`, `0.258`.
fn number(value: f32, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" { "0" } else { text }.to_owned()
}

/// A hue in degrees, from 0 up to 360 left out, with up to `decimals` decimals.
fn angle(degrees: f32, decimals: i32) -> String {
    let scale = 10_f32.powi(decimals);
    let degrees = (degrees.rem_euclid(360.) * scale).round() / scale;
    number(
        if degrees >= 360. { 0. } else { degrees },
        decimals as usize,
    )
}

/// 3, 4, 6 or 8 hex digits, the last of 4 and 8 being alpha.
fn hex_color(hex: &str) -> Option<([f32; 3], f32)> {
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    let digits: Vec<u32> = match hex.len() {
        3 | 4 => (0..hex.len())
            .rev()
            .map(|i| ((value >> (4 * i)) & 0xf) * 0x11)
            .collect(),
        6 | 8 => (0..hex.len() / 2)
            .rev()
            .map(|i| (value >> (8 * i)) & 0xff)
            .collect(),
        _ => return None,
    };
    let channel = |i: usize| digits.get(i).map_or(1., |&byte| byte as f32 / 255.);
    Some(([channel(0), channel(1), channel(2)], channel(3)))
}

/// A CSS color function's red, green and blue, from 0 to 1, out of gamut included, and its
/// opacity.
fn function(text: &str) -> Option<([f32; 3], f32)> {
    let (name, rest) = text.split_once('(')?;
    let arguments = rest.strip_suffix(')')?;
    let ([a, b, c], alpha) = channels(arguments)?;
    let alpha = alpha.map_or(1., |alpha| alpha.fraction(1.));
    let rgb = match name.trim().to_ascii_lowercase().as_str() {
        "rgb" | "rgba" => [a, b, c].map(|value| value.fraction(255.)),
        "hsl" | "hsla" => hsl(a.degrees()?, b.fraction(100.), c.fraction(100.)),
        "hwb" => hwb(a.degrees()?, b.fraction(100.), c.fraction(100.)),
        "oklab" => oklab(a.fraction(1.), b.share(OK_PERCENT), c.share(OK_PERCENT)),
        "oklch" => {
            let (lightness, chroma, hue) = (a.fraction(1.), b.share(OK_PERCENT), c.degrees()?);
            let (sin, cos) = hue.to_radians().sin_cos();
            oklab(lightness, chroma * cos, chroma * sin)
        }
        _ => return None,
    };
    Some((rgb, alpha))
}

/// The three channels of a color function's arguments, comma separated or not, and the alpha
/// after them.
fn channels(arguments: &str) -> Option<([Value; 3], Option<Value>)> {
    let (channels, alpha) = if arguments.contains(',') {
        let parts: Vec<_> = arguments.split(',').collect();
        match parts.as_slice() {
            [a, b, c] => (vec![*a, *b, *c], None),
            [a, b, c, alpha] => (vec![*a, *b, *c], Some(*alpha)),
            _ => return None,
        }
    } else {
        let (channels, alpha) = match arguments.split_once('/') {
            Some((channels, alpha)) => (channels, Some(alpha)),
            None => (arguments, None),
        };
        (channels.split_whitespace().collect(), alpha)
    };
    let alpha = match alpha {
        Some(alpha) => Some(Value::read(alpha)?),
        None => None,
    };
    let [a, b, c] = channels.as_slice() else {
        return None;
    };
    Some(([Value::read(a)?, Value::read(b)?, Value::read(c)?], alpha))
}

#[derive(Clone, Copy, Debug)]
enum Value {
    Number(f32),
    Percent(f32),
    Degrees(f32),
}

impl Value {
    fn read(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        if text == "none" {
            return Some(Self::Number(0.));
        }
        let number = |unit: &str| {
            text.strip_suffix(unit)
                .and_then(|number| number.parse::<f32>().ok())
                .filter(|number| number.is_finite())
        };
        if let Some(percent) = number("%") {
            return Some(Self::Percent(percent));
        }
        for (unit, degrees) in [
            ("deg", 1.),
            ("grad", 0.9),
            ("rad", 180. / std::f32::consts::PI),
            ("turn", 360.),
        ] {
            if let Some(angle) = number(unit) {
                return Some(Self::Degrees(angle * degrees));
            }
        }
        number("").map(Self::Number)
    }

    /// From 0 to 1: a number out of `full`, a percentage out of 100.
    fn fraction(self, full: f32) -> f32 {
        match self {
            Self::Number(number) | Self::Degrees(number) => number / full,
            Self::Percent(percent) => percent / 100.,
        }
    }

    /// A number as it is, a percentage of `full`.
    fn share(self, full: f32) -> f32 {
        match self {
            Self::Number(number) | Self::Degrees(number) => number,
            Self::Percent(percent) => percent / 100. * full,
        }
    }

    /// A hue: an angle, or a number of degrees.
    fn degrees(self) -> Option<f32> {
        match self {
            Self::Number(degrees) | Self::Degrees(degrees) => Some(degrees),
            Self::Percent(_) => None,
        }
    }
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let (saturation, lightness) = (saturation.clamp(0., 1.), lightness.clamp(0., 1.));
    let chroma = saturation * lightness.min(1. - lightness);
    [0., 8., 4.].map(|n| {
        let k = (n + hue.rem_euclid(360.) / 30.) % 12.;
        lightness - chroma * (k - 3.).min(9. - k).clamp(-1., 1.)
    })
}

fn hwb(hue: f32, white: f32, black: f32) -> [f32; 3] {
    let (white, black) = (white.clamp(0., 1.), black.clamp(0., 1.));
    if white + black >= 1. {
        return [white / (white + black); 3];
    }
    hsl(hue, 1., 0.5).map(|channel| channel * (1. - white - black) + white)
}

/// Björn Ottosson's Oklab to sRGB.
fn oklab(lightness: f32, a: f32, b: f32) -> [f32; 3] {
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(gamma)
}

/// From linear light to sRGB's curve.
fn gamma(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1. / 2.4) - 0.055
    }
}

/// From sRGB's curve to linear light.
fn linear(channel: f32) -> f32 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<u32> {
        Color::parse(text).map(Color::rgb)
    }

    fn near(text: &str, expected: u32) -> bool {
        parse(text).is_some_and(|color| {
            [16, 8, 0].into_iter().all(|shift| {
                let channel = |color: u32| ((color >> shift) & 0xff) as i32;
                (channel(color) - channel(expected)).abs() <= 1
            })
        })
    }

    #[test]
    fn reads_hex_of_every_length() {
        assert_eq!(parse("#7C5CFF"), Some(0x7c5cff));
        assert_eq!(parse("#fa0"), Some(0xffaa00));
        assert_eq!(parse("#fa08"), Some(0xffaa00));
        assert_eq!(parse("#7C5CFF80"), Some(0x7c5cff));
        assert_eq!(parse("  #fff  "), Some(0xffffff));
        assert_eq!(parse("#7C5CFZ"), None);
        assert_eq!(parse("#12345"), None);
    }

    #[test]
    fn reads_hex_without_its_hash_only_when_it_mixes_letters_and_numbers() {
        assert_eq!(parse("7C5CFF"), Some(0x7c5cff));
        assert_eq!(parse("123456"), None);
        assert_eq!(parse("facade"), None);
        assert_eq!(parse("fff"), None);
    }

    #[test]
    fn reads_rgb_with_commas_or_spaces() {
        assert_eq!(parse("rgb(255, 0, 0)"), Some(0xff0000));
        assert_eq!(parse("RGBA(255, 128, 0, 0.5)"), Some(0xff8000));
        assert_eq!(parse("rgb(255 128 0 / 50%)"), Some(0xff8000));
        assert_eq!(parse("rgb(100%, 50%, 0%)"), Some(0xff8000));
        assert_eq!(parse("rgb(none 0 0)"), Some(0));
    }

    #[test]
    fn reads_hsl_and_hwb() {
        assert_eq!(parse("hsl(120, 100%, 50%)"), Some(0x00ff00));
        assert_eq!(parse("hsl(0deg 100% 50%)"), Some(0xff0000));
        assert_eq!(parse("hsla(240, 100%, 50%, 1)"), Some(0x0000ff));
        assert_eq!(parse("hsl(0.5turn 100% 50%)"), Some(0x00ffff));
        assert_eq!(parse("hsl(-120 100% 50%)"), Some(0x0000ff));
        assert_eq!(parse("hwb(0 0% 0%)"), Some(0xff0000));
        assert_eq!(parse("hwb(0 100% 100%)"), Some(0x808080));
    }

    #[test]
    fn reads_oklab_and_oklch() {
        assert!(near("oklch(62.8% 0.2577 29.23)", 0xff0000));
        assert!(near("oklch(0.628 0.2577 29.23deg)", 0xff0000));
        assert!(near("oklab(0.628 0.2249 0.1258)", 0xff0000));
        assert!(near("oklch(1 0 0)", 0xffffff));
        assert!(near("oklch(0% 0 0)", 0x000000));
    }

    fn notations(text: &str) -> Vec<String> {
        Color::parse(text)
            .unwrap()
            .notations()
            .into_iter()
            .map(|(_, notation)| notation)
            .collect()
    }

    #[test]
    fn writes_every_notation() {
        assert_eq!(
            notations("#7c5cff"),
            [
                "#7C5CFF",
                "rgb(124 92 255)",
                "hsl(251.8 100% 68%)",
                "oklch(0.599 0.2299 286.2)"
            ]
        );
        assert_eq!(
            notations("rgb(255, 0, 0)"),
            [
                "#FF0000",
                "rgb(255 0 0)",
                "hsl(0 100% 50%)",
                "oklch(0.628 0.2577 29.23)"
            ]
        );
        assert_eq!(
            notations("#fff"),
            [
                "#FFFFFF",
                "rgb(255 255 255)",
                "hsl(0 0% 100%)",
                "oklch(1 0 0)"
            ]
        );
    }

    #[test]
    fn keeps_the_opacity() {
        assert_eq!(
            notations("#7C5CFF80"),
            [
                "#7C5CFF80",
                "rgb(124 92 255 / 50%)",
                "hsl(251.8 100% 68% / 50%)",
                "oklch(0.599 0.2299 286.2 / 50%)"
            ]
        );
        assert_eq!(notations("rgba(255, 128, 0, 0.5)")[0], "#FF800080");
        assert_eq!(notations("hsl(0 100% 50% / 25%)")[1], "rgb(255 0 0 / 25%)");
        assert_eq!(notations("#fa08")[0], "#FFAA0088");
    }

    #[test]
    fn notations_read_back_as_the_same_color() {
        for text in [
            "#7C5CFF", "#0EA5E9", "#22C55E", "#F59E0B", "#808080", "#000000", "#FFFFFF",
        ] {
            for notation in notations(text) {
                assert!(near(&notation, parse(text).unwrap()), "{text}: {notation}");
            }
        }
    }

    #[test]
    fn rejects_what_is_not_one_color() {
        for text in [
            "rgb(1, 2)",
            "rgb(a, b, c)",
            "hsl()",
            "rgb(1, 2, 3",
            "lab(50 20 30)",
            "rgb(1, 2, 3) and more",
            "hsl(10%, 50%, 50%)",
            "call(1, 2, 3)",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
