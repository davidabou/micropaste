use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHDefExtractIconW, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetIconInfo, HICON, ICON_BIG, ICON_SMALL, ICONINFO, SM_CXICON,
    SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::HSTRING;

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

/// An app's icon, `size` pixels square, as RGBA rows: a packaged app's from its package, by
/// its app ID, else its executable's.
pub fn app_icon(executable: &Path, app_id: Option<&str>, size: u32) -> Option<Vec<u8>> {
    app_id
        .and_then(|app_id| packaged_icon(app_id, size))
        .or_else(|| executable_icon(executable, size))
}

/// A packaged app's icon, as the Start menu shows it.
fn packaged_icon(app_id: &str, size: u32) -> Option<Vec<u8>> {
    let item: IShellItemImageFactory = unsafe {
        SHCreateItemFromParsingName(
            &HSTRING::from(format!("shell:AppsFolder\\{app_id}")),
            None::<&IBindCtx>,
        )
    }
    .ok()?;
    let extent = size as i32;
    let bitmap = unsafe {
        item.GetImage(
            SIZE {
                cx: extent,
                cy: extent,
            },
            SIIGBF_ICONONLY,
        )
    }
    .ok()?;
    let pixels = bits(bitmap, size);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
    }
    let mut pixels = pixels?;
    // Its colors come premultiplied by their alpha.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
    Some(pixels)
}

fn executable_icon(executable: &Path, size: u32) -> Option<Vec<u8>> {
    let path = HSTRING::from(executable);
    let mut icon = HICON::default();
    unsafe { SHDefExtractIconW(&path, 0, 0, Some(&mut icon), None, size) }
        .ok()
        .ok()?;
    if icon.is_invalid() {
        return None;
    }
    let rgba = to_rgba(icon, size);
    unsafe { DestroyIcon(icon) }.ok();
    rgba
}

fn to_rgba(icon: HICON, size: u32) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let color = bits(info.hbmColor, size);
    let mask = bits(info.hbmMask, size);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
    }
    let mut pixels = color?;
    // An icon without alpha is cut out by its mask instead: white where it is see-through.
    if pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
        for (pixel, mask) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask?.as_chunks::<4>().0)
        {
            pixel[3] = if mask[0] == 0 { u8::MAX } else { 0 };
        }
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(pixels)
}

/// A bitmap's pixels as 32-bit BGRA rows, from the top.
fn bits(bitmap: HBITMAP, size: u32) -> Option<Vec<u8>> {
    if bitmap.is_invalid() {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    unsafe {
        let dc = CreateCompatibleDC(None);
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            size,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        (rows == size as i32).then_some(pixels)
    }
}
