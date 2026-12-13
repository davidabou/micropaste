use tauri::{AppHandle, PhysicalPosition, WebviewWindow};

use crate::settings;

const SCREEN_MARGIN: f64 = 12.0;
const CARET_GAP: f64 = 8.0;

/// Put the window back where it was last left, or at the bottom right the first time.
pub fn restore(app: &AppHandle, window: &WebviewWindow) {
    if let Some((width, height)) = settings::window_size(app) {
        let _ = window.set_size(tauri::LogicalSize::new(width, height));
    }
    match settings::window_position(app) {
        Some((x, y)) if on_screen(window, x, y) => {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
        _ => bottom_right(window),
    }
}

/// Caret mode places the window next to the focused input, before Micropaste takes focus.
pub fn before_show(app: &AppHandle, window: &WebviewWindow) {
    if settings::position_mode(app) == "caret" {
        place_at_caret(window);
    }
}

/// The title bar moves the window: the top native border must not start a resize instead.
#[cfg(windows)]
pub fn allow_top_drag(window: &WebviewWindow) {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{HTCAPTION, HTTOP, HTTOPLEFT, HTTOPRIGHT, WM_NCHITTEST};

    unsafe extern "system" fn hit_test(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        if msg == WM_NCHITTEST && matches!(result.0 as u32, HTTOP | HTTOPLEFT | HTTOPRIGHT) {
            return LRESULT(HTCAPTION as isize);
        }
        result
    }

    if let Ok(hwnd) = window.hwnd() {
        let _ = unsafe { SetWindowSubclass(hwnd, Some(hit_test), 0x4D50_5041, 0) };
    }
}

pub fn save(app: &AppHandle, window: &WebviewWindow) {
    if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
        let logical = size.to_logical::<u32>(scale);
        let _ = settings::set_window_size(app, logical.width, logical.height);
    }
    if let Ok(position) = window.outer_position() {
        let _ = settings::set_window_position(app, position.x, position.y);
    }
}

fn on_screen(window: &WebviewWindow, x: i32, y: i32) -> bool {
    let Ok(monitors) = window.available_monitors() else { return false };
    monitors.iter().any(|monitor| {
        let position = monitor.position();
        let size = monitor.size();
        x >= position.x && x < position.x + size.width as i32 && y >= position.y && y < position.y + size.height as i32
    })
}

fn bottom_right(window: &WebviewWindow) {
    let (Ok(Some(monitor)), Ok(size)) = (window.primary_monitor(), window.outer_size()) else { return };
    let area = monitor.work_area();
    let margin = (SCREEN_MARGIN * monitor.scale_factor()).round() as i32;
    let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
    let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
    let position = PhysicalPosition::new(x.max(area.position.x), y.max(area.position.y));
    let _ = window.set_position(position);
}

#[cfg(windows)]
fn place_at_caret(window: &WebviewWindow) {
    use std::mem::size_of;

    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId,
    };

    const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() {
        return;
    }
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)) };
    if pid == std::process::id() {
        return;
    }
    let mut buffer = [0u16; 64];
    let len = unsafe { GetClassNameW(foreground, &mut buffer) };
    let class = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
    if SHELL_CLASSES.contains(&class.as_str()) {
        return;
    }

    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if unsafe { GetGUIThreadInfo(thread, &mut info) }.is_err() || info.hwndCaret.is_invalid() {
        return;
    }
    let caret = info.rcCaret;
    if caret.right <= caret.left || caret.bottom <= caret.top {
        return;
    }

    // rcCaret is in the caret window's client coordinates, not screen coordinates.
    let mut top_left = POINT { x: caret.left, y: caret.top };
    let mut bottom = POINT { x: caret.left, y: caret.bottom };
    if !unsafe { ClientToScreen(info.hwndCaret, &mut top_left) }.as_bool()
        || !unsafe { ClientToScreen(info.hwndCaret, &mut bottom) }.as_bool()
    {
        return;
    }

    let point = POINT { x: bottom.x, y: bottom.y };
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut monitor_info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut monitor_info) }.as_bool() {
        return;
    }
    let work = monitor_info.rcWork;
    let Ok(size) = window.outer_size() else { return };
    let width = size.width as i32;
    let height = size.height as i32;
    let gap = (CARET_GAP * window.scale_factor().unwrap_or(1.0)).round() as i32;

    let mut x = top_left.x;
    let mut y = bottom.y + gap;
    if y + height > work.bottom {
        y = top_left.y - height - gap;
    }
    let max_x = (work.right - width).max(work.left);
    let max_y = (work.bottom - height).max(work.top);
    x = x.clamp(work.left, max_x);
    y = y.clamp(work.top, max_y);

    let _ = window.set_position(PhysicalPosition::new(x, y));
}

#[cfg(not(windows))]
fn place_at_caret(_window: &WebviewWindow) {}
