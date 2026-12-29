use std::sync::mpsc::channel;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT};

pub struct Hotkey(u32);

impl Hotkey {
    pub fn new(letter: u8, pressed: impl Fn() + Send + 'static) -> Option<Self> {
        let (tell, hear) = channel();
        std::thread::spawn(move || unsafe {
            let held = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            let ready = RegisterHotKey(None, 1, held, u32::from(letter)).is_ok();
            let _ = tell.send(ready.then(|| GetCurrentThreadId()));
            let mut message = MSG::default();
            while ready && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_HOTKEY {
                    pressed();
                }
            }
            if ready {
                let _ = UnregisterHotKey(None, 1);
            }
        });
        hear.recv().ok().flatten().map(Self)
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
