use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use gpui::{Pixels, Point, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GWL_EXSTYLE, GWLP_WNDPROC, GetCursorPos, GetWindowLongPtrW, LWA_ALPHA,
    MA_NOACTIVATE, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongPtrW,
    WM_MOUSEACTIVATE, WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

use super::AppWindow;

// One overlay per process: the window procedure it installs reads these.
static GPUI_PROC: AtomicIsize = AtomicIsize::new(0);
static NO_ACTIVATE: AtomicBool = AtomicBool::new(true);

// GPUI answers WM_MOUSEACTIVATE with MA_ACTIVATE, so any press would take the focus.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && NO_ACTIVATE.load(Ordering::Relaxed) {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    let gpui: WNDPROC = unsafe { std::mem::transmute(GPUI_PROC.load(Ordering::Relaxed)) };
    unsafe { CallWindowProcW(gpui, hwnd, msg, wparam, lparam) }
}

/// The always-on-top window of the companion: never activated while compact, and transparent
/// to clicks outside the companion's shape.
pub struct Overlay {
    hwnd: HWND,
}

impl Overlay {
    pub fn attach(window: &Window) -> Self {
        let handle = HasWindowHandle::window_handle(window).expect("window handle");
        let RawWindowHandle::Win32(raw) = handle.as_raw() else {
            unreachable!("not a Win32 window")
        };
        let hwnd = HWND(raw.hwnd.get() as *mut c_void);
        let this = Self { hwnd };
        this.set_ex_style(WS_EX_NOACTIVATE.0, true);
        // Windows 11 rounds and shadows every top-level window, a transparent one included.
        unsafe {
            let corners = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corners as *const _ as *const c_void,
                size_of_val(&corners) as u32,
            );
            let policy = DWMNCRP_DISABLED;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                &policy as *const _ as *const c_void,
                size_of_val(&policy) as u32,
            );
        }
        // Layered, so that WS_EX_TRANSPARENT lets clicks through; without attributes it is never shown.
        this.set_ex_style(WS_EX_LAYERED.0, true);
        let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) };
        let gpui =
            unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, window_proc as *const () as isize) };
        GPUI_PROC.store(gpui, Ordering::Relaxed);
        this
    }

    /// The cursor relative to the window's client area, where GPUI draws, in logical pixels.
    pub fn cursor(&self, scale: f32) -> Option<Point<Pixels>> {
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor).ok()?;
            ScreenToClient(self.hwnd, &mut cursor).ok().ok()?;
        }
        Some(point(
            px(cursor.x as f32 / scale),
            px(cursor.y as f32 / scale),
        ))
    }

    /// Lets clicks through to the windows below. The caller polls the cursor against the
    /// companion's shape, since a click-through window gets no mouse events.
    pub fn set_click_through(&self, through: bool) {
        self.set_ex_style(WS_EX_TRANSPARENT.0, through);
    }

    pub fn set_activatable(&self, activatable: bool) {
        NO_ACTIVATE.store(!activatable, Ordering::Relaxed);
        self.set_ex_style(WS_EX_NOACTIVATE.0, !activatable);
    }

    /// Brings the overlay to the foreground, so it gets the keyboard.
    pub fn activate(&self) -> bool {
        unsafe { SetForegroundWindow(self.hwnd).as_bool() }
    }

    /// The foreground window, unless it is the overlay itself.
    pub fn foreground_app(&self) -> Option<AppWindow> {
        AppWindow::foreground().filter(|app| app.0 != self.hwnd)
    }

    fn set_ex_style(&self, flag: u32, on: bool) {
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let next = if on {
                style | flag as isize
            } else {
                style & !(flag as isize)
            };
            if next != style {
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next);
            }
        }
    }
}
