//! The settings window: a regular window, opened from the panel's cog or the tray icon.

use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, Context, Entity, FontWeight, Global, IntoElement, ParentElement,
    Render, SharedString, Styled, Task, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowControlArea, WindowHandle, WindowKind, WindowOptions, div, prelude::*, px,
};
use sound::{Sound, play};
use state::{Clips, Settings};
use ui::{ActiveTheme, ButtonStyle, Slider, SliderEvent, button, segmented, switch};

/// In the taskbar and Alt+Tab.
const WINDOW_TITLE: &str = "Micropaste settings";
/// In the window's own title bar.
const TITLE: &str = "Settings";
const TITLE_SIZE: f32 = 13.;
/// Windows' own caption buttons are this wide.
const CAPTION_BUTTON: f32 = 46.;
/// Windows 11's icon font, which its own caption buttons use.
const CAPTION_FONT: &str = "Segoe Fluent Icons";
const CAPTION_GLYPH_SIZE: f32 = 10.;
const MINIMIZE_GLYPH: &str = "\u{E921}";
const CLOSE_GLYPH: &str = "\u{E8BB}";
const PADDING: f32 = 24.;
const VALUE_SIZE: f32 = 13.;
const SLIDER_GAP: f32 = 10.;
/// The volume moves by 1%, with a tick on the track every 5%.
const VOLUME_STEP: f32 = 0.01;
const VOLUME_TICKS: f32 = 0.05;
const SECTION_GAP: f32 = 22.;
const SECTION_TITLE_SIZE: f32 = 11.;
const SECTION_TITLE_GAP: f32 = 8.;
const ROW_PADDING: [f32; 2] = [16., 14.];
const ROW_GAP: f32 = 16.;
const LABEL_SIZE: f32 = 13.;
const DESCRIPTION_SIZE: f32 = 11.5;
/// The clear button asks again, then forgets it was clicked after this long.
const CONFIRM_FOR: Duration = Duration::from_secs(3);

const SLEEP_DELAYS: [(Option<u32>, &str); 5] = [
    (Some(10), "10 s"),
    (Some(20), "20 s"),
    (Some(60), "1 min"),
    (Some(300), "5 min"),
    (None, "Never"),
];
const HISTORY_PERIODS: [(Option<u32>, &str); 5] = [
    (Some(1), "1 day"),
    (Some(7), "1 week"),
    (Some(30), "1 month"),
    (Some(365), "1 year"),
    (None, "Forever"),
];

/// The settings window, while it is open.
#[derive(Clone, Copy)]
struct OpenSettings(WindowHandle<SettingsWindow>);

impl Global for OpenSettings {}

/// Opens the settings window, or brings it to the front.
pub fn open(cx: &mut App) {
    if let Some(OpenSettings(handle)) = cx.try_global::<OpenSettings>().copied()
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let theme = *cx.theme();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            theme.metrics.settings_window,
            cx,
        ))),
        // The window draws its own title bar, the system's would clash with it.
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
            appears_transparent: true,
            ..Default::default()
        }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    let window = cx.open_window(options, move |window, cx| {
        platform::set_window_icon(window, |size| crate::companion::icon(size, cx));
        cx.new(SettingsWindow::new)
    });
    cx.spawn(async move |cx| match window.await {
        Ok(handle) => cx.update(|cx| cx.set_global(OpenSettings(handle))),
        Err(error) => eprintln!("micropaste: the settings could not open ({error:#})"),
    })
    .detach();
}

/// Choices for a segmented control.
fn options<T: Copy>(choices: &[(T, &'static str)]) -> Vec<(T, SharedString)> {
    choices
        .iter()
        .map(|&(value, label)| (value, SharedString::from(label)))
        .collect()
}

pub struct SettingsWindow {
    settings: Entity<Settings>,
    clips: Entity<Clips>,
    volume: Entity<Slider>,
    /// Clearing the history was asked once: the next click clears it.
    confirm_clear: Option<Task<()>>,
}

impl SettingsWindow {
    fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::global(cx);
        let clips = Clips::global(cx);
        let volume = settings.read(cx).volume();
        let volume = cx.new(|_| Slider::new(volume, VOLUME_STEP).with_ticks(VOLUME_TICKS));
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&clips, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&volume, |this, _, event: &SliderEvent, cx| match *event {
            SliderEvent::Changed(volume) => {
                this.settings
                    .update(cx, |settings, cx| settings.set_volume(volume, cx));
                cx.notify();
            }
            // A sample at the new level.
            SliderEvent::Released(_) => play(Sound::Tink),
        })
        .detach();
        Self {
            settings,
            clips,
            volume,
            confirm_clear: None,
        }
    }

    fn clear_history(&mut self, cx: &mut Context<Self>) {
        if self.confirm_clear.take().is_some() {
            self.clips.update(cx, |clips, cx| clips.clear_history(cx));
        } else {
            self.confirm_clear = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CONFIRM_FOR).await;
                let _ = this.update(cx, |this, cx| {
                    this.confirm_clear = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let colors = theme.colors;
        let settings = self.settings.read(cx);
        let (sleep_after, keep_days, launch) = (
            settings.sleep_after(),
            settings.keep_history_days(),
            settings.launch_at_startup(),
        );
        let volume = self.volume.read(cx).value();
        let count = self.clips.read(cx).count();
        let update = {
            let settings = self.settings.clone();
            move |cx: &mut App, change: &dyn Fn(&mut Settings, &mut Context<Settings>)| {
                settings.update(cx, |settings, cx| change(settings, cx));
            }
        };

        // Built first: they need the window and `cx` mutably.
        let sleep_choice = segmented(
            "sleep-after",
            &options(&SLEEP_DELAYS),
            sleep_after,
            window,
            cx,
            {
                let update = update.clone();
                move |seconds, _, cx| {
                    update(cx, &|settings, cx| settings.set_sleep_after(seconds, cx))
                }
            },
        );
        let keep_choice = segmented(
            "keep-history",
            &options(&HISTORY_PERIODS),
            keep_days,
            window,
            cx,
            {
                let update = update.clone();
                move |days, _, cx| {
                    update(cx, &|settings, cx| settings.set_keep_history_days(days, cx))
                }
            },
        );

        let sound = section(
            "Sound",
            [slider_row(
                "Volume",
                if volume > 0. {
                    format!("{}%", (volume * 100.).round())
                } else {
                    "Off".to_owned()
                },
                self.volume.clone(),
                cx,
            )],
            cx,
        );
        let companion = section(
            "Companion",
            [stacked_row(
                "Falls asleep after",
                "Without anything happening.",
                sleep_choice,
                cx,
            )],
            cx,
        );
        let confirming = self.confirm_clear.is_some();
        let history = section(
            "History",
            [
                stacked_row(
                    "Keep clips for",
                    "Since their last copy. Favorites are always kept.",
                    keep_choice,
                    cx,
                ),
                row(
                    "Clear history",
                    Some(
                        if count == 1 {
                            "1 clip. Favorites stay.".to_owned()
                        } else {
                            format!("{count} clips. Favorites stay.")
                        }
                        .into(),
                    ),
                    button(
                        "clear-history",
                        if confirming {
                            "Click again to clear"
                        } else {
                            "Clear"
                        },
                        ButtonStyle::Danger,
                        cx,
                        {
                            let this = cx.entity().downgrade();
                            move |_, cx| {
                                let _ = this.update(cx, |this, cx| this.clear_history(cx));
                            }
                        },
                    ),
                    cx,
                ),
            ],
            cx,
        );
        let general = section(
            "General",
            [row(
                "Launch at startup",
                Some("Start Micropaste when you sign in to Windows.".into()),
                switch("launch-at-startup", launch, cx, {
                    let update = update.clone();
                    move |on, _, cx| {
                        update(cx, &|settings, cx| settings.set_launch_at_startup(on, cx))
                    }
                }),
                cx,
            )],
            cx,
        );

        let content = div()
            .id("settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(PADDING))
            .pb(px(PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .child(sound)
            .child(companion)
            .child(history)
            .child(general);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.window)
            .font_family(theme.font_family)
            .text_color(colors.text)
            .child(title_bar(cx))
            .child(content)
    }
}

/// The title, where the window is dragged from, and Windows' minimize and close buttons,
/// drawn as Windows draws them.
fn title_bar(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let caption = |id: &'static str, area, glyph: &'static str, hover, hover_text| {
        div()
            .id(id)
            .window_control_area(area)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(CAPTION_BUTTON))
            .h_full()
            .font_family(CAPTION_FONT)
            .text_size(px(CAPTION_GLYPH_SIZE))
            .text_color(colors.text)
            .hover(move |button| button.bg(hover).text_color(hover_text))
            .child(glyph)
    };
    div()
        .flex()
        .flex_none()
        .h(theme.metrics.title_bar)
        .child(
            div()
                .id("title")
                .window_control_area(WindowControlArea::Drag)
                .flex()
                .flex_1()
                .items_center()
                .pl(px(PADDING))
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(TITLE),
        )
        .child(caption(
            "minimize",
            WindowControlArea::Min,
            MINIMIZE_GLYPH,
            colors.caption_hover,
            colors.text,
        ))
        .child(caption(
            "close",
            WindowControlArea::Close,
            CLOSE_GLYPH,
            colors.close_hover,
            colors.close_hover_text,
        ))
}

fn section<const N: usize>(
    title: &'static str,
    rows: [gpui::AnyElement; N],
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .flex()
        .flex_col()
        .gap(px(SECTION_TITLE_GAP))
        .child(
            div()
                .text_size(px(SECTION_TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text_faint)
                .child(title.to_uppercase()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(theme.metrics.card_radius)
                .border_1()
                .border_color(colors.card_border)
                .bg(colors.card)
                .children(rows.into_iter().enumerate().map(|(i, row)| {
                    div()
                        .when(i > 0, |row| row.border_t_1().border_color(colors.divider))
                        .child(row)
                })),
        )
}

/// A label and its description above a control that spans the card.
fn stacked_row(
    label: &'static str,
    description: &'static str,
    control: impl IntoElement,
    cx: &App,
) -> gpui::AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(SLIDER_GAP))
        .px(px(ROW_PADDING[0]))
        .py(px(ROW_PADDING[1]))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(DESCRIPTION_SIZE))
                        .text_color(colors.text_muted)
                        .child(description),
                ),
        )
        .child(control)
        .into_any_element()
}

/// A label and its value above a slider that spans the card.
fn slider_row(
    label: &'static str,
    value: String,
    slider: Entity<Slider>,
    cx: &App,
) -> gpui::AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_col()
        .gap(px(SLIDER_GAP))
        .px(px(ROW_PADDING[0]))
        .py(px(ROW_PADDING[1]))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(VALUE_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text)
                        .child(value),
                ),
        )
        .child(slider)
        .into_any_element()
}

fn row(
    label: &'static str,
    description: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> gpui::AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .px(px(ROW_PADDING[0]))
        .py(px(ROW_PADDING[1]))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .children(description.map(|description| {
                    div()
                        .text_size(px(DESCRIPTION_SIZE))
                        .text_color(colors.text_muted)
                        .child(description)
                })),
        )
        .child(control)
        .into_any_element()
}
