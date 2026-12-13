use futures::StreamExt;
use gpui::{AsyncApp, WindowHandle};
use platform::{Tray, TrayEvent, TrayItem};
use views::companion::{self, Companion};

const OPEN: usize = 0;
const SETTINGS: usize = 1;
const QUIT: usize = 3;

/// Shows the tray icon and answers it, for as long as the app runs.
pub async fn run(companion: WindowHandle<Companion>, cx: &mut AsyncApp) {
    let menu = vec![
        TrayItem::Action("Open Micropaste"),
        TrayItem::Action("Settings…"),
        TrayItem::Separator,
        TrayItem::Action("Quit Micropaste"),
    ];
    let tray = cx.update(|cx| Tray::new("Micropaste", |size| companion::icon(size, cx), menu));
    let Some((tray, mut events)) = tray else {
        eprintln!("micropaste: could not add the tray icon");
        return;
    };
    while let Some(event) = events.next().await {
        match event {
            TrayEvent::Click => {
                let _ = companion.update(cx, |companion, window, cx| companion.toggle(window, cx));
            }
            TrayEvent::Menu(OPEN) => {
                let _ = companion.update(cx, |companion, window, cx| companion.show(window, cx));
            }
            TrayEvent::Menu(SETTINGS) => cx.update(views::settings::open),
            TrayEvent::Menu(QUIT) => {
                // Removed before quitting, or a dead icon stays until the cursor passes over it.
                drop(tray);
                cx.update(|cx| cx.quit());
                return;
            }
            TrayEvent::Menu(_) => {}
        }
    }
}
