use std::cell::RefCell;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NIN_SELECT,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, GetSystemMetrics, HICON, MF_SEPARATOR, MF_STRING, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CONTEXTMENU, WM_NULL, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, w};

use super::icon;
use crate::{TrayEvent, TrayItem};

const CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
// NIN_SELECT | NINF_KEY: the icon chosen with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

struct State {
    events: UnboundedSender<TrayEvent>,
    items: Vec<TrayItem>,
    icon: NOTIFYICONDATAW,
    /// Sent to every top-level window when Explorer restarts: the icon must be added again.
    taskbar_created: u32,
}

// The tray window lives on the main thread, like the GPUI windows that share its message loop.
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The app's icon in the notification area, with a menu on right click.
pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

impl Tray {
    /// Adds the icon, drawn by `pixels` (RGBA, row by row) at the size the system asks for.
    pub fn new(
        tooltip: &str,
        pixels: impl FnOnce(u32) -> Vec<u8>,
        items: Vec<TrayItem>,
    ) -> Option<(Self, UnboundedReceiver<TrayEvent>)> {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
        let icon = icon::from_rgba(size, &pixels(size))?;
        let hwnd = window()?;
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: CALLBACK,
            hIcon: icon,
            ..Default::default()
        };
        for (slot, unit) in data.szTip.iter_mut().zip(tooltip.encode_utf16().take(127)) {
            *slot = unit;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        if !add(&data) {
            unsafe {
                let _ = DestroyWindow(hwnd);
                let _ = DestroyIcon(icon);
            }
            return None;
        }
        let (events, receiver) = unbounded();
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        STATE.with_borrow_mut(|state| {
            *state = Some(State {
                events,
                items,
                icon: data,
                taskbar_created,
            })
        });
        Some((Self { hwnd, icon }, receiver))
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if let Some(state) = STATE.with_borrow_mut(Option::take) {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &state.icon) };
        }
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyIcon(self.icon);
        }
    }
}

fn add(data: &NOTIFYICONDATAW) -> bool {
    unsafe {
        Shell_NotifyIconW(NIM_ADD, data).as_bool()
            && Shell_NotifyIconW(NIM_SETVERSION, data).as_bool()
    }
}

/// A hidden top-level window for the icon's messages: a message-only window would miss
/// Explorer's broadcast when it restarts.
fn window() -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: w!("MicropasteTray"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("MicropasteTray"),
            w!("Micropaste"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == CALLBACK {
        // Version 4: the event in the low word, the anchor point in wparam.
        match (lparam.0 & 0xffff) as u32 {
            NIN_SELECT | NIN_KEYSELECT => send(TrayEvent::Click),
            WM_CONTEXTMENU => {
                let x = (wparam.0 & 0xffff) as i16 as i32;
                let y = ((wparam.0 >> 16) & 0xffff) as i16 as i32;
                if let Some(index) = menu(hwnd, x, y) {
                    send(TrayEvent::Menu(index));
                }
            }
            _ => {}
        }
        return LRESULT(0);
    }
    let restarted = STATE.with_borrow(|state| {
        state
            .as_ref()
            .filter(|state| msg == state.taskbar_created)
            .map(|state| state.icon)
    });
    if let Some(icon) = restarted {
        add(&icon);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn send(event: TrayEvent) {
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            let _ = state.events.unbounded_send(event);
        }
    });
}

/// Shows the menu at the given point and returns the index of the item chosen.
fn menu(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    let items = STATE.with_borrow(|state| state.as_ref().map(|state| state.items.clone()))?;
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (index, item) in items.iter().enumerate() {
            let _ = match item {
                TrayItem::Action(label) => {
                    AppendMenuW(menu, MF_STRING, index + 1, &HSTRING::from(*label))
                }
                TrayItem::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, None),
            };
        }
        // Without the foreground, the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            x,
            y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        (chosen.0 > 0).then(|| chosen.0 as usize - 1)
    }
}
