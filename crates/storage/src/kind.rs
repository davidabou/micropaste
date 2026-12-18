use std::path::Path;

use crate::code;
use crate::color::Color;

/// What a clip holds: an image, files, or text whose kind is guessed when it is copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Link,
    Color,
    Code,
    Image,
    /// Where the files copied are, one path per line: the files themselves are not kept.
    Files,
}

impl Kind {
    /// The kind of a text clip.
    pub fn of(text: &str) -> Self {
        let text = text.trim();
        if Color::parse(text).is_some() {
            Self::Color
        } else if is_link(text) {
            Self::Link
        } else if code::is_code(text) {
            Self::Code
        } else {
            Self::Text
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Link => "link",
            Self::Color => "color",
            Self::Code => "code",
            Self::Image => "image",
            Self::Files => "files",
        }
    }

    pub(crate) fn read(value: &str) -> Self {
        match value {
            "link" => Self::Link,
            "color" => Self::Color,
            "code" => Self::Code,
            "image" => Self::Image,
            "files" => Self::Files,
            _ => Self::Text,
        }
    }

    /// The paths of a `Files` clip.
    pub fn paths(text: &str) -> impl Iterator<Item = &Path> {
        text.lines().map(Path::new)
    }

    /// The address of a `Link` clip, with a scheme: `https://github.com/zed` for
    /// `github.com/zed`.
    pub fn address(text: &str) -> String {
        let text = text.trim();
        if text.contains("://") {
            text.to_owned()
        } else {
            format!("https://{text}")
        }
    }

    /// The site of a `Link` clip, in lowercase: `github.com` for `https://GitHub.com/zed`.
    pub fn host(text: &str) -> Option<String> {
        let text = text.trim();
        is_link(text).then(|| host(text).to_lowercase())
    }

    /// The color of a `Color` clip, as `0xRRGGBBAA`: hex, `rgb()`, `hsl()`, `oklch()`…
    pub fn color(text: &str) -> Option<u32> {
        Color::parse(text).map(Color::rgba)
    }
}

/// A web address, with or without its scheme: `github.com/zed-industries/zed`.
fn is_link(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) {
        return false;
    }
    let labels: Vec<_> = host(text).split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.chars().any(char::is_alphabetic))
}

fn host(link: &str) -> &str {
    let rest = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    rest.split('/').next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_the_kind() {
        assert_eq!(Kind::of("#7C5CFF"), Kind::Color);
        assert_eq!(Kind::of("#fff"), Kind::Color);
        assert_eq!(
            Kind::of("https://github.com/zed-industries/zed"),
            Kind::Link
        );
        assert_eq!(Kind::of("meetmimiq.com"), Kind::Link);
        assert_eq!(
            Kind::of("cargo add rusqlite --features bundled"),
            Kind::Code
        );
        assert_eq!(Kind::of("fn main() { }"), Kind::Code);
        assert_eq!(Kind::of("12 rue des Lilas, 75011 Paris"), Kind::Text);
        assert_eq!(Kind::of("3.14"), Kind::Text);
        assert_eq!(Kind::of("#7C5CFZ"), Kind::Text);
        assert_eq!(Kind::of("rgb(124, 92, 255)"), Kind::Color);
        assert_eq!(Kind::of("oklch(0.7 0.15 30)"), Kind::Color);
        assert_eq!(Kind::of("Rendez-vous demain ; 14h"), Kind::Text);
    }

    #[test]
    fn a_link_names_its_host() {
        assert_eq!(
            Kind::host("https://GitHub.com/zed-industries/zed").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            Kind::host("meetmimiq.com").as_deref(),
            Some("meetmimiq.com")
        );
        assert_eq!(Kind::host("hello world"), None);
    }

    #[test]
    fn reads_short_and_long_hex_colors() {
        assert_eq!(Kind::color("#7C5CFF"), Some(0x7c5cffff));
        assert_eq!(Kind::color("#fa0"), Some(0xffaa00ff));
        assert_eq!(Kind::color("#7C5CFF80"), Some(0x7c5cff80));
    }
}
