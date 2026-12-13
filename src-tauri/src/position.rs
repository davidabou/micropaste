use tauri::{AppHandle, PhysicalPosition, WebviewWindow};

use crate::settings;

const SCREEN_MARGIN: f64 = 12.0;
const MOUSE_GAP: f64 = 12.0;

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

/// A window resized while hidden can keep its creation size until shown: apply it again.
pub fn apply_size(app: &AppHandle, window: &WebviewWindow) {
    if let Some((width, height)) = settings::window_size(app) {
        let _ = window.set_size(tauri::LogicalSize::new(width, height));
    }
}

/// Saves the size the OS reports while the user is resizing, not a getter read later.
pub fn save_size(app: &AppHandle, window: &WebviewWindow, size: tauri::PhysicalSize<u32>) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let logical = size.to_logical::<u32>(scale);
    let _ = settings::set_window_size(app, logical.width, logical.height);
}

/// Mouse mode places the window next to the pointer, before Micropaste takes focus.
pub fn before_show(app: &AppHandle, window: &WebviewWindow) {
    if settings::position_mode(app) == "mouse" {
        place_at_mouse(app, window);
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
    // The size is saved from WindowEvent::Resized: reading it again before hiding can return
    // the creation size and overwrite the size the user just chose.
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
fn place_at_mouse(app: &AppHandle, window: &WebviewWindow) {
    use std::mem::size_of;

    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor) }.is_err() {
        return;
    }
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut monitor_info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut monitor_info) }.as_bool() {
        return;
    }
    let work = monitor_info.rcWork;
    let scale = window.scale_factor().unwrap_or(1.0);
    let (width, height) = settings::window_size(app)
        .map(|(width, height)| ((f64::from(width) * scale).round() as i32, (f64::from(height) * scale).round() as i32))
        .or_else(|| window.outer_size().ok().map(|size| (size.width as i32, size.height as i32)))
        .unwrap_or((800, 452));
    let gap = (MOUSE_GAP * scale).round() as i32;

    // Bottom right of the pointer, flipped to the other side when the screen edge is reached.
    let mut x = cursor.x + gap;
    let mut y = cursor.y + gap;
    if x + width > work.right {
        x = cursor.x - width - gap;
    }
    if y + height > work.bottom {
        y = cursor.y - height - gap;
    }
    let max_x = (work.right - width).max(work.left);
    let max_y = (work.bottom - height).max(work.top);
    x = x.clamp(work.left, max_x);
    y = y.clamp(work.top, max_y);

    let _ = window.set_position(PhysicalPosition::new(x, y));
}

#[cfg(not(windows))]
fn place_at_mouse(_app: &AppHandle, _window: &WebviewWindow) {}
