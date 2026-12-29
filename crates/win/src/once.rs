use sha2::{Digest, Sha256};
use std::path::Path;
use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::HSTRING;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Show,
    Add,
    Quit,
}

const CALLS: [Call; 3] = [Call::Show, Call::Add, Call::Quit];

pub struct Only(#[allow(dead_code)] HANDLE);

fn name(folder: &Path, end: &str) -> HSTRING {
    let hash = Sha256::digest(folder.to_string_lossy().to_lowercase());
    let hash: String = hash.iter().take(8).map(|byte| format!("{byte:02x}")).collect();
    HSTRING::from(format!("VibeTasks-{hash}{end}"))
}

fn bell(folder: &Path, call: Call) -> HSTRING {
    name(folder, &format!("-{call:?}"))
}

pub fn only(folder: &Path, wait: u32) -> Option<Only> {
    unsafe {
        let mutex = CreateMutexW(None, false, &name(folder, "")).ok()?;
        let got = WaitForSingleObject(mutex, wait);
        (got == WAIT_OBJECT_0 || got == WAIT_ABANDONED).then_some(Only(mutex))
    }
}

pub fn call(folder: &Path, call: Call) -> bool {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        OpenEventW(EVENT_MODIFY_STATE, false, &bell(folder, call)).is_ok_and(|event| SetEvent(event).is_ok())
    }
}

pub fn listen(folder: &Path, heard: impl Fn(Call) + Send + 'static) {
    let names = CALLS.map(|call| bell(folder, call));
    let events: Vec<isize> =
        names.iter().filter_map(|name| unsafe { CreateEventW(None, false, false, name) }.ok()).map(|event| event.0 as isize).collect();
    if events.len() < CALLS.len() {
        return;
    }
    std::thread::spawn(move || {
        let events: Vec<HANDLE> = events.into_iter().map(|event| HANDLE(event as *mut _)).collect();
        loop {
            let got = unsafe { WaitForMultipleObjects(&events, false, INFINITE) };
            match CALLS.get(got.0.wrapping_sub(WAIT_OBJECT_0.0) as usize) {
                Some(call) => heard(*call),
                None => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_one_runs_per_folder() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (first, second) = (one.path().to_path_buf(), two.path().to_path_buf());
        let held = only(&first, 0);
        assert!(held.is_some());
        assert!(std::thread::spawn(move || only(&first, 0).is_none()).join().unwrap());
        assert!(only(&second, 0).is_some());
    }

    #[test]
    fn the_first_one_hears_the_second() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!call(folder.path(), Call::Show));
        let (tell, hear) = std::sync::mpsc::channel();
        listen(folder.path(), move |call| tell.send(call).unwrap());
        for wanted in [Call::Add, Call::Show, Call::Quit] {
            assert!(call(folder.path(), wanted));
            assert_eq!(hear.recv_timeout(Duration::from_secs(5)), Ok(wanted));
        }
    }
}
