/// What a clip holds: an image, or text whose kind is guessed when it is copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Link,
    Color,
    Code,
    Image,
}

const COMMANDS: [&str; 5] = ["npm", "cargo", "git", "pnpm", "bun"];

impl Kind {
    /// The kind of a text clip.
    pub fn of(text: &str) -> Self {
        let text = text.trim();
        if is_hex_color(text) {
            Self::Color
        } else if is_link(text) {
            Self::Link
        } else if is_code(text) {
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
        }
    }

    pub(crate) fn read(value: &str) -> Self {
        match value {
            "link" => Self::Link,
            "color" => Self::Color,
            "code" => Self::Code,
            "image" => Self::Image,
            _ => Self::Text,
        }
    }

    /// The site of a `Link` clip, in lowercase: `github.com` for `https://GitHub.com/zed`.
    pub fn host(text: &str) -> Option<String> {
        let text = text.trim();
        is_link(text).then(|| host(text).to_lowercase())
    }

    /// The color of a `Color` clip, as `0xRRGGBB`.
    pub fn color(text: &str) -> Option<u32> {
        let hex = text.trim().strip_prefix('#')?;
        let value = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            6 => Some(value),
            3 => {
                let [r, g, b] = [8, 4, 0].map(|shift| (value >> shift) & 0xf);
                Some(((r * 0x11) << 16) | ((g * 0x11) << 8) | (b * 0x11))
            }
            _ => None,
        }
    }
}

fn is_hex_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit()))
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

fn is_code(text: &str) -> bool {
    text.contains(['{', '}', ';'])
        || text.contains("=>")
        || text.contains("()")
        || COMMANDS.iter().any(|command| {
            text.strip_prefix(command)
                .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        })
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
        assert_eq!(Kind::of("micropaste.abou.dev"), Kind::Link);
        assert_eq!(
            Kind::of("cargo add rusqlite --features bundled"),
            Kind::Code
        );
        assert_eq!(Kind::of("fn main() { }"), Kind::Code);
        assert_eq!(Kind::of("12 rue des Lilas, 75011 Paris"), Kind::Text);
        assert_eq!(Kind::of("3.14"), Kind::Text);
        assert_eq!(Kind::of("#7C5CFZ"), Kind::Text);
    }

    #[test]
    fn a_link_names_its_host() {
        assert_eq!(
            Kind::host("https://GitHub.com/zed-industries/zed").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            Kind::host("micropaste.abou.dev").as_deref(),
            Some("micropaste.abou.dev")
        );
        assert_eq!(Kind::host("hello world"), None);
    }

    #[test]
    fn reads_short_and_long_hex_colors() {
        assert_eq!(Kind::color("#7C5CFF"), Some(0x7c5cff));
        assert_eq!(Kind::color("#fa0"), Some(0xffaa00));
    }
}
