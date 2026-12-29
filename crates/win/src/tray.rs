use crate::once::Call;
use std::cell::RefCell;
use std::sync::mpsc::channel;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON,
    IDI_APPLICATION, LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};
use windows::core::{HSTRING, PCWSTR, w};

const TOLD: u32 = WM_APP + 1;

#[derive(Clone)]
pub struct Labels {
    pub show: String,
    pub add: String,
    pub quit: String,
}

struct State {
    labels: Labels,
    again: u32,
    heard: Box<dyn Fn(Call)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub struct Tray(isize);

fn tell(call: Call) {
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            (state.heard)(call);
        }
    });
}

fn sign(window: HWND) -> NOTIFYICONDATAW {
    let own = unsafe { GetModuleHandleW(None).and_then(|own| LoadIconW(Some(own.into()), PCWSTR(1 as *const u16))) };
    let icon: HICON = own.or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION) }).unwrap_or_default();
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TOLD,
        hIcon: icon,
        ..Default::default()
    };
    for (to, from) in data.szTip.iter_mut().zip("VibeTasks".encode_utf16()) {
        *to = from;
    }
    data
}

fn menu(window: HWND) -> Option<Call> {
    let labels = STATE.with_borrow(|state| state.as_ref().map(|state| state.labels.clone()))?;
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(labels.show));
        let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(labels.add));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 3, &HSTRING::from(labels.quit));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let _ = SetForegroundWindow(window);
        let got = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        [None, Some(Call::Show), Some(Call::Add), Some(Call::Quit)].get(got.0 as usize).copied().flatten()
    }
}

unsafe extern "system" fn hook(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    let again = STATE.with_borrow(|state| state.as_ref().map_or(0, |state| state.again));
    match message {
        TOLD if long.0 as u32 == WM_LBUTTONUP => tell(Call::Show),
        TOLD if long.0 as u32 == WM_RBUTTONUP => {
            if let Some(call) = menu(window) {
                tell(call);
            }
        }
        WM_CLOSE => unsafe { drop(DestroyWindow(window)) },
        WM_DESTROY => unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &sign(window));
            PostQuitMessage(0);
        },
        _ if message == again && again != 0 => unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &sign(window));
        },
        _ => return unsafe { DefWindowProcW(window, message, wide, long) },
    }
    LRESULT(0)
}

fn window() -> windows::core::Result<HWND> {
    unsafe {
        let own = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(hook), hInstance: own.into(), lpszClassName: w!("VibeTasksTray"), ..Default::default() };
        RegisterClassW(&class);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("VibeTasksTray"), None, WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(own.into()), None)
    }
}

impl Tray {
    pub fn new(labels: Labels, heard: impl Fn(Call) + Send + 'static) -> Option<Self> {
        let (send, hear) = channel();
        std::thread::spawn(move || unsafe {
            let again = RegisterWindowMessageW(w!("TaskbarCreated"));
            STATE.set(Some(State { labels, again, heard: Box::new(heard) }));
            let window = window().ok();
            let _ = send.send(window.map(|window| window.0 as isize));
            let Some(window) = window else { return };
            let _ = Shell_NotifyIconW(NIM_ADD, &sign(window));
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        });
        hear.recv().ok().flatten().map(Self)
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.0 as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
