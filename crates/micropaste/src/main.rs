mod window;

use gpui::App;

fn main() {
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(|cx: &mut App| {
            ui::init(cx);
            state::init(cx);
            window::open_companion(cx);
        });
}
