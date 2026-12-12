mod window;

use gpui::App;

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        ui::init(cx);
        window::open_companion(cx);
    });
}
