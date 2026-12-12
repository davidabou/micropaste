use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, SetForegroundWindow,
};

/// A top-level window of another app, such as the one a paste goes back to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppWindow(pub(super) HWND);

impl AppWindow {
    pub(super) fn foreground() -> Option<Self> {
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.is_invalid()).then_some(Self(hwnd))
    }

    pub fn title(self) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(self.0, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    pub fn activate(self) -> bool {
        unsafe { SetForegroundWindow(self.0).as_bool() }
    }

    pub fn is_foreground(self) -> bool {
        Self::foreground() == Some(self)
    }
}
