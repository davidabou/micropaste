use windows::Win32::System::DataExchange::{
    GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    RegisterClipboardFormatW,
};
use windows::core::w;

use super::app_window::AppWindow;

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
pub fn clipboard_source() -> Option<String> {
    unsafe { GetClipboardOwner() }
        .ok()
        .filter(|hwnd| !hwnd.is_invalid())
        .map(AppWindow)
        .or_else(AppWindow::foreground)
        .and_then(AppWindow::app_name)
}
