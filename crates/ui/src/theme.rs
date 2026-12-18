use gpui::{App, Global, Hsla, Pixels, Size, hsla, px, rgb, size};

#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub body: Hsla,
    /// The body's 1 px border runs a 135° gradient between these two.
    pub body_border_from: Hsla,
    pub body_border_to: Hsla,
    pub eye: Hsla,
    /// On the companion asleep in winter.
    pub snow: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,
    pub row_hover: Hsla,
    pub row_selected: Hsla,
    pub tile: Hsla,
    pub tile_border: Hsla,
    /// The light squares behind a see-through color.
    pub checker: Hsla,
    pub search: Hsla,
    pub search_border: Hsla,
    pub text_selection: Hsla,
    pub divider: Hsla,
    pub pill: Hsla,
    pub pill_text: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub chip_active: Hsla,
    /// A tab a clip is dragged over.
    pub chip_drop: Hsla,
    /// The dashed outline of the tabs a dragged clip can go to.
    pub chip_outline: Hsla,
    pub bubble: Hsla,
    pub bubble_border: Hsla,
    /// The right click's menu: the bubble's color, opaque.
    pub menu: Hsla,
    pub scrollbar: Hsla,
    /// The settings window's background, its title bar included.
    pub window: Hsla,
    pub card: Hsla,
    pub card_border: Hsla,
    /// A switch's track when off, and a segmented control's background.
    pub control: Hsla,
    pub control_hover: Hsla,
    /// A switch's track when on, and the chosen segment.
    pub control_on: Hsla,
    pub control_on_text: Hsla,
    pub knob: Hsla,
    pub danger: Hsla,
    pub danger_background: Hsla,
    /// The title bar's buttons, hovered: the close one turns red, as in Windows.
    pub caption_hover: Hsla,
    pub close_hover: Hsla,
    pub close_hover_text: Hsla,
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
    pub settings_window: Size<Pixels>,
    pub card_radius: Pixels,
    pub control_radius: Pixels,
    pub title_bar: Pixels,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub font_family: &'static str,
    /// Code's, monospaced.
    pub code_font_family: &'static str,
    pub colors: Colors,
    pub metrics: Metrics,
}

impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        let white = |alpha| hsla(0., 0., 1., alpha);
        Self {
            font_family: "Outfit",
            code_font_family: "Geist Mono",
            colors: Colors {
                body: rgb(0x0a0a0a).into(),
                body_border_from: white(0.32),
                body_border_to: white(0.07),
                eye: white(1.),
                snow: rgb(0xeaf2fb).into(),
                text: rgb(0xececef).into(),
                text_muted: rgb(0x71717a).into(),
                text_faint: rgb(0x6f6f78).into(),
                row_hover: white(0.05),
                row_selected: white(0.075),
                tile: white(0.07),
                tile_border: white(0.06),
                checker: white(0.1),
                search: white(0.045),
                search_border: white(0.06),
                text_selection: white(0.18),
                divider: white(0.06),
                pill: white(0.06),
                pill_text: rgb(0x8b8b93).into(),
                chip: white(0.045),
                chip_hover: white(0.08),
                chip_active: white(0.14),
                chip_drop: white(0.22),
                chip_outline: white(0.3),
                bubble: hsla(240. / 360., 0.08, 0.05, 0.92),
                bubble_border: white(0.1),
                menu: hsla(240. / 360., 0.08, 0.05, 1.),
                scrollbar: white(0.16),
                window: rgb(0x0c0c0d).into(),
                card: white(0.03),
                card_border: white(0.06),
                control: white(0.08),
                control_hover: white(0.12),
                control_on: rgb(0xececef).into(),
                control_on_text: rgb(0x0a0a0a).into(),
                knob: rgb(0xececef).into(),
                danger: rgb(0xf87171).into(),
                danger_background: hsla(0., 0.9, 0.6, 0.12),
                caption_hover: white(0.06),
                close_hover: rgb(0xc42b1c).into(),
                close_hover_text: white(1.),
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
                settings_window: size(px(520.), px(640.)),
                card_radius: px(14.),
                control_radius: px(8.),
                title_bar: px(40.),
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
