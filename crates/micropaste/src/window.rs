use gpui::{
    App, AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
    point, size,
};
use ui::ActiveTheme;
use views::companion::Companion;

use crate::tray;

/// Opens the companion's window, then its tray icon, sized for the open panel plus room for overshoot on every side, in the bottom-right corner of the
/// primary display's work area (above the taskbar).
pub fn open_companion(cx: &mut App) {
    let Some(display) = cx.primary_display() else {
        eprintln!("micropaste: no display to show the companion on");
        return;
    };
    let metrics = cx.theme().metrics;
    let work_area = display.visible_bounds();
    let window_size = size(
        metrics.panel.width + metrics.overshoot * 2.,
        metrics.panel.height + metrics.overshoot * 2.,
    );
    // The margin is transparent and lets clicks through, so it may overlap the taskbar.
    let origin = point(
        work_area.right() - metrics.right_gap - metrics.panel.width - metrics.overshoot,
        work_area.bottom() - metrics.taskbar_gap - metrics.panel.height - metrics.overshoot,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, window_size))),
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // The companion is almost always inactive, and must still animate at full rate.
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..Default::default()
    };
    let window = cx.open_window(options, |window, cx| {
        cx.new(|cx| Companion::new(window, cx))
    });
    cx.spawn(async move |cx| match window.await {
        Ok(companion) => tray::run(companion, cx).await,
        Err(error) => eprintln!("micropaste: could not open the companion: {error:#}"),
    })
    .detach();
}
