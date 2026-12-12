use gpui::{App, Global, Hsla, Pixels, Size, hsla, px, rgb, size};

#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub body: Hsla,
    /// The body's 1 px border runs a 135° gradient between these two.
    pub body_border_from: Hsla,
    pub body_border_to: Hsla,
    pub eye: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,
    pub row_hover: Hsla,
    pub row_selected: Hsla,
    pub tile: Hsla,
    pub tile_border: Hsla,
    pub search: Hsla,
    pub search_border: Hsla,
    pub text_selection: Hsla,
    pub divider: Hsla,
    pub pill: Hsla,
    pub pill_text: Hsla,
    pub bubble: Hsla,
    pub bubble_border: Hsla,
    pub scrollbar: Hsla,
}

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    /// Side of the compact companion.
    pub companion: Pixels,
    /// The open clips panel.
    pub panel: Size<Pixels>,
    pub panel_radius: Pixels,
    pub panel_header: Pixels,
    /// Room around the panel in the companion's window, for springs that overshoot.
    pub overshoot: Pixels,
    /// From the companion's window to the right edge of the work area.
    pub right_gap: Pixels,
    /// From the companion's window to the taskbar.
    pub taskbar_gap: Pixels,
    pub row_radius: Pixels,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub font_family: &'static str,
    pub colors: Colors,
    pub metrics: Metrics,
}

impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        let white = |alpha| hsla(0., 0., 1., alpha);
        Self {
            font_family: "Outfit",
            colors: Colors {
                body: rgb(0x0a0a0a).into(),
                body_border_from: white(0.32),
                body_border_to: white(0.07),
                eye: white(1.),
                text: rgb(0xececef).into(),
                text_muted: rgb(0x71717a).into(),
                text_faint: rgb(0x6f6f78).into(),
                row_hover: white(0.05),
                row_selected: white(0.075),
                tile: white(0.07),
                tile_border: white(0.06),
                search: white(0.045),
                search_border: white(0.06),
                text_selection: white(0.18),
                divider: white(0.06),
                pill: white(0.06),
                pill_text: rgb(0x8b8b93).into(),
                bubble: hsla(240. / 360., 0.08, 0.05, 0.92),
                bubble_border: white(0.1),
                scrollbar: white(0.16),
            },
            metrics: Metrics {
                companion: px(48.),
                panel: size(px(328.), px(440.)),
                panel_radius: px(22.),
                panel_header: px(52.),
                overshoot: px(16.),
                right_gap: px(14.),
                taskbar_gap: px(12.),
                row_radius: px(10.),
            },
        }
    }
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}
