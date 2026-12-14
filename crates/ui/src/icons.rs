//! Icons from Gravity UI (MIT, assets/icons/gravity-ui/LICENSE), embedded in the binary.

use std::borrow::Cow;

use gpui::{AssetSource, Hsla, Result, SharedString, Styled, Svg, svg};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    CircleMinus,
    CopyArrowRight,
    CurlyBrackets,
    FontCase,
    Gear,
    Link,
    Magnifier,
    Pencil,
    Plus,
    Star,
    StarFill,
    TrashBin,
}

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        const ICONS: &[(IconName, &str, &[u8])] = &[$((
            IconName::$name,
            concat!("icons/gravity-ui/", $file),
            include_bytes!(concat!("../../../assets/icons/gravity-ui/", $file)),
        )),*];
    };
}

icons! {
    CircleMinus => "circle-minus.svg",
    CopyArrowRight => "copy-arrow-right.svg",
    CurlyBrackets => "curly-brackets.svg",
    FontCase => "font-case.svg",
    Gear => "gear.svg",
    Link => "link.svg",
    Magnifier => "magnifier.svg",
    Pencil => "pencil.svg",
    Plus => "plus.svg",
    Star => "star.svg",
    StarFill => "star-fill.svg",
    TrashBin => "trash-bin.svg",
}

impl IconName {
    pub fn path(self) -> &'static str {
        ICONS
            .iter()
            .find(|(name, ..)| *name == self)
            .map_or("", |(_, path, _)| path)
    }
}

/// An icon in `color`, sized by the caller. An SVG does not inherit the text color: without
/// one of its own, it draws nothing.
pub fn icon(name: IconName, color: Hsla) -> Svg {
    svg().path(name.path()).text_color(color)
}

/// The app's embedded assets, for `Application::with_assets`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(_, icon_path, _)| *icon_path == path)
            .map(|(.., bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(_, icon_path, _)| icon_path.starts_with(path))
            .map(|(_, icon_path, _)| SharedString::from(*icon_path))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_served() {
        for (name, ..) in ICONS {
            let bytes = Assets.load(name.path()).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"));
        }
    }
}
