use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, HGDIOBJ,
};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, HICON, ICON_BIG, ICON_SMALL, ICONINFO, SM_CXICON, SM_CXSMICON,
    SendMessageW, WM_SETICON,
};

// Icons by size, made once: a window icon must live as long as the window.
thread_local! {
    static ICONS: RefCell<HashMap<u32, HICON>> = RefCell::new(HashMap::new());
}

/// Gives the window an icon, for the taskbar and Alt+Tab, drawn by `pixels` (RGBA, row by
/// row) at each size Windows shows it.
pub fn set_window_icon(window: &Window, pixels: impl Fn(u32) -> Vec<u8>) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(raw.hwnd.get() as *mut c_void);
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    for (metric, kind) in [(SM_CXICON, ICON_BIG), (SM_CXSMICON, ICON_SMALL)] {
        let size = unsafe { GetSystemMetricsForDpi(metric, dpi) }.max(16) as u32;
        let icon = ICONS.with_borrow_mut(|icons| {
            if let Some(icon) = icons.get(&size) {
                return Some(*icon);
            }
            let icon = from_rgba(size, &pixels(size))?;
            icons.insert(size, icon);
            Some(icon)
        });
        if let Some(icon) = icon {
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                )
            };
        }
    }
}

/// An icon from RGBA pixels, `size` by `size`.
pub(super) fn from_rgba(size: u32, rgba: &[u8]) -> Option<HICON> {
    let side = size as i32;
    if rgba.len() != (size * size * 4) as usize {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            // Negative: rows from the top.
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), rgba.len());
        for (to, [r, g, b, a]) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            *to = [*b, *g, *r, *a];
        }
        // With a 32-bit color bitmap the alpha decides, and the mask is ignored.
        let mask = CreateBitmap(side, side, 1, 1, None);
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        });
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon.ok()
    }
}
