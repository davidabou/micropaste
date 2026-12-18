use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::DROPFILES;
use windows::core::w;

use super::app_window::AppWindow;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const DROPEFFECT_COPY: u32 = 1;

/// Adds a bitmap of `rgba` (rows from the top) to what the clipboard holds: some apps, such as
/// Paint, read no PNG.
pub fn add_bitmap_to_clipboard(width: u32, height: u32, rgba: &[u8]) {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        // Positive: rows from the bottom, which every app reads.
        biHeight: height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: width * height * 4,
        ..Default::default()
    };
    let row = width as usize * 4;
    if rgba.len() != row * height as usize {
        return;
    }
    let size = size_of::<BITMAPINFOHEADER>() + rgba.len();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, size) {
            let memory = GlobalLock(global).cast::<u8>();
            if memory.is_null() {
                let _ = GlobalFree(Some(global));
            } else {
                let dib = std::slice::from_raw_parts_mut(memory, size);
                let (head, pixels) = dib.split_at_mut(size_of::<BITMAPINFOHEADER>());
                head.copy_from_slice(std::slice::from_raw_parts(
                    (&raw const header).cast::<u8>(),
                    size_of::<BITMAPINFOHEADER>(),
                ));
                for (to, from) in pixels
                    .chunks_exact_mut(row)
                    .zip(rgba.chunks_exact(row).rev())
                {
                    for (to, from) in to
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(from.as_chunks::<4>().0)
                    {
                        *to = [from[2], from[1], from[0], from[3]];
                    }
                }
                let _ = GlobalUnlock(global);
                // The clipboard owns the memory once set, and only then.
                if SetClipboardData(CF_DIB, Some(HANDLE(global.0))).is_err() {
                    let _ = GlobalFree(Some(global));
                }
            }
        }
        let _ = CloseClipboard();
    }
}

/// Puts files on the clipboard as Explorer copies them: pasted there, they are copied.
pub fn write_files_to_clipboard<'a>(paths: impl IntoIterator<Item = &'a Path>) {
    let data = drop_files(paths);
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if EmptyClipboard().is_ok() {
            set_clipboard_data(CF_HDROP, &data);
            set_clipboard_data(preferred_drop_effect(), &DROPEFFECT_COPY.to_le_bytes());
        }
        let _ = CloseClipboard();
    }
}

/// Paths as Windows hands files over, in `CF_HDROP`.
pub(super) fn drop_files<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Vec<u8> {
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    let mut names: Vec<u16> = paths
        .into_iter()
        .flat_map(|path| path.as_os_str().encode_wide().chain([0]))
        .collect();
    // The list ends with an empty name.
    names.push(0);
    let mut data = unsafe {
        std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<DROPFILES>())
    }
    .to_vec();
    data.extend(names.iter().flat_map(|unit| unit.to_le_bytes()));
    data
}

/// The format saying whether files handed over are to be copied or moved.
pub(super) fn preferred_drop_effect() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}

/// A copy of `bytes` in memory Windows can hand over to another app.
pub(super) fn global(bytes: &[u8]) -> Option<HGLOBAL> {
    unsafe {
        let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let memory = GlobalLock(global).cast::<u8>();
        if memory.is_null() {
            let _ = GlobalFree(Some(global));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), memory, bytes.len());
        let _ = GlobalUnlock(global);
        Some(global)
    }
}

/// Adds `bytes` in `format` to the clipboard, open.
unsafe fn set_clipboard_data(format: u32, bytes: &[u8]) {
    let Some(global) = global(bytes) else {
        return;
    };
    unsafe {
        // The clipboard owns the memory once set, and only then.
        if SetClipboardData(format, Some(HANDLE(global.0))).is_err() {
            let _ = GlobalFree(Some(global));
        }
    }
}

/// Counts the clipboard's changes, across every app.
pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Whether the app that wrote the clipboard asked history tools to skip it: password managers
/// do, for instance.
pub fn clipboard_is_private() -> bool {
    [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("Clipboard Viewer Ignore"),
    ]
    .into_iter()
    .any(|name| unsafe {
        let format = RegisterClipboardFormatW(name);
        format != 0 && IsClipboardFormatAvailable(format).is_ok()
    })
}

/// The name of the app that wrote the clipboard, or of the app in front when the writer left
/// no window behind.
pub fn clipboard_source() -> Option<crate::SourceApp> {
    unsafe { GetClipboardOwner() }
        .ok()
        .filter(|hwnd| !hwnd.is_invalid())
        .map(AppWindow)
        .or_else(AppWindow::foreground)
        .and_then(AppWindow::source_app)
}
