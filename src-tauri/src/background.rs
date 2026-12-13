use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::plugin::TauriPlugin;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, WebviewWindow, WindowEvent, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::ShortcutState;

use crate::{position, settings, win_shortcut};

pub const HIDDEN_ARG: &str = "--hidden";

const OPEN_LABEL: &str = "Open Micropaste";

pub const LAUNCH_AT_STARTUP_EVENT: &str = "launch-at-startup-changed";

struct TrayItems {
    open: MenuItem<Wry>,
    startup: CheckMenuItem<Wry>,
}

struct PageState {
    ready: bool,
    show_when_ready: bool,
}

// Vue renders the page (no prerendered HTML): shown before, the window would be empty
static PAGE: Mutex<PageState> = Mutex::new(PageState { ready: false, show_when_ready: false });

const BLUR_GRACE: Duration = Duration::from_millis(300);
/// Focus can move away right after showing (tray menu, window manager): don't hide then.
static LAST_SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

pub fn page_ready(app: &AppHandle) {
    let show = {
        let mut page = PAGE.lock().unwrap();
        page.ready = true;
        std::mem::take(&mut page.show_when_ready)
    };
    if show {
        show_window(app);
    }
}

pub fn show_window(app: &AppHandle) {
    {
        let mut page = PAGE.lock().unwrap();
        if !page.ready {
            page.show_when_ready = true;
            return;
        }
    }
    if let Some(window) = app.get_webview_window("main") {
        let hidden = !window.is_visible().unwrap_or(false);
        // Before showing: resize events from the show itself must not overwrite the saved size.
        *LAST_SHOWN.lock().unwrap() = Some(Instant::now());
        if hidden {
            position::apply_size(app, &window);
            position::before_show(app, &window);
        }
        let _ = window.unminimize();
        let _ = window.show();
        if hidden {
            // A window resized while hidden can keep its creation size until shown.
            position::apply_size(app, &window);
        }
        let _ = window.set_focus();
    }
}

pub fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        position::save(app, &window);
        let _ = window.hide();
        *LAST_SHOWN.lock().unwrap() = None;
    }
}

fn just_shown() -> bool {
    LAST_SHOWN.lock().unwrap().as_ref().is_some_and(|shown| shown.elapsed() < BLUR_GRACE)
}

/// Losing focus while the pointer is still over the window is a border click, not an outside
/// click: resizing or dragging must not hide it.
#[cfg(windows)]
fn cursor_over_window(window: &WebviewWindow) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetCursorPos, WindowFromPoint};

    let Ok(own) = window.hwnd() else { return false };
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        return false;
    }
    let under = unsafe { WindowFromPoint(point) };
    !under.is_invalid() && unsafe { GetAncestor(under, GA_ROOT) } == own
}

#[cfg(not(windows))]
fn cursor_over_window(_window: &WebviewWindow) -> bool {
    false
}

pub fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let in_front = window.is_visible().unwrap_or(false)
        && !window.is_minimized().unwrap_or(false)
        && window.is_focused().unwrap_or(false);
    if in_front {
        hide_window(app);
    } else {
        show_window(app);
    }
}

pub fn shortcut_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed && !settings::RECORDING_SHORTCUT.load(Ordering::Relaxed) {
                toggle_window(app);
            }
        })
        .build()
}

pub fn setup(app: &mut App) -> tauri::Result<()> {
    let window = app.get_webview_window("main").expect("main window");

    #[cfg(windows)]
    position::allow_top_drag(&window);
    position::restore(app.handle(), &window);

    let hidden = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            position::save(hidden.app_handle(), &hidden);
            let _ = hidden.hide();
        }
        WindowEvent::Resized(size) if !just_shown() && hidden.is_visible().unwrap_or(false) => {
            position::save_size(hidden.app_handle(), &hidden, *size);
        }
        WindowEvent::Focused(false)
            if settings::hide_on_blur(hidden.app_handle())
                && !just_shown()
                && !cursor_over_window(&hidden)
                && !crate::save::DIALOG_OPEN.load(Ordering::Relaxed) =>
        {
            position::save(hidden.app_handle(), &hidden);
            let _ = hidden.hide();
        }
        _ => {}
    });

    if !std::env::args().any(|arg| arg == HIDDEN_ARG) {
        show_window(app.handle());
    }

    win_shortcut::start(app.handle());
    let shortcut = settings::shortcut(app.handle());
    if let Err(e) = settings::register_shortcut(app.handle(), &shortcut) {
        eprintln!("[shortcut] cannot register {shortcut}: {e}");
    }

    settings::restore_launch_at_startup(app.handle());
    create_tray(app, &shortcut)
}

/// muda can't show Win in an accelerator: the text after a tab shows like one in Windows menus.
fn open_item(shortcut: &str) -> (String, Option<&str>) {
    if win_shortcut::uses_win(shortcut) {
        (format!("{OPEN_LABEL}\t{}", shortcut.replace("Super", "Win")), None)
    } else {
        (OPEN_LABEL.to_string(), Some(shortcut))
    }
}

pub fn show_shortcut_in_tray(app: &AppHandle, shortcut: &str) {
    let open = &app.state::<TrayItems>().open;
    let (label, accelerator) = open_item(shortcut);
    let _ = open.set_accelerator(accelerator);
    open.set_text(label).ok();
}

pub fn show_launch_at_startup_in_tray(app: &AppHandle, enabled: bool) {
    let _ = app.state::<TrayItems>().startup.set_checked(enabled);
}

fn create_tray(app: &App, shortcut: &str) -> tauri::Result<()> {
    let (label, accelerator) = open_item(shortcut);
    let open = MenuItem::with_id(app, "open", label, true, accelerator)?;
    let startup_enabled = app.autolaunch().is_enabled().unwrap_or(false);
    let startup = CheckMenuItem::with_id(app, "startup", "Launch at startup", true, startup_enabled, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Micropaste", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &startup, &quit])?;
    app.manage(TrayItems { open, startup });

    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Micropaste")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "startup" => {
                let enabled = app.autolaunch().is_enabled().unwrap_or(false);
                if let Ok(enabled) = settings::set_launch_at_startup(app, !enabled) {
                    let _ = app.emit(LAUNCH_AT_STARTUP_EVENT, enabled);
                }
            }
            "quit" => {
                if let Some(window) = app.get_webview_window("main") {
                    position::save(app, &window);
                }
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}
