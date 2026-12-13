mod tray;
mod window;

use gpui::App;
use state::Settings;

fn main() {
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(|cx: &mut App| {
            ui::init(cx);
            sound::init();
            state::init(cx);
            apply_volume(cx);
            window::open_companion(cx);
        });
}

/// Plays the sounds at the volume the settings set.
fn apply_volume(cx: &mut App) {
    let settings = Settings::global(cx);
    sound::set_volume(settings.read(cx).volume());
    cx.observe(&settings, |settings, cx| {
        sound::set_volume(settings.read(cx).volume())
    })
    .detach();
}
