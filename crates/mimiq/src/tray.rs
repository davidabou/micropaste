use futures::StreamExt;
use gpui::{AsyncApp, WindowHandle};
use platform::{Tray, TrayEvent, TrayItem};
use views::companion::{self, Companion};

const OPEN: usize = 0;
const WRAPPED: usize = 1;
const SETTINGS: usize = 2;
const QUIT: usize = 4;

/// Shows the tray icon and answers it, for as long as the app runs.
pub async fn run(companion: WindowHandle<Companion>, cx: &mut AsyncApp) {
    let menu = vec![
        TrayItem::Action("Open Mimiq"),
        TrayItem::Action("Your year in review"),
        TrayItem::Action("Settings…"),
        TrayItem::Separator,
        TrayItem::Action("Quit Mimiq"),
    ];
    let tray = cx.update(|cx| Tray::new("Mimiq", |size| companion::icon(size, cx), menu));
    let Some((tray, mut events)) = tray else {
        eprintln!("mimiq: could not add the tray icon");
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
            TrayEvent::Menu(WRAPPED) => {
                let _ = companion.update(cx, |companion, window, cx| {
                    companion.open_wrapped(window, cx)
                });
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
