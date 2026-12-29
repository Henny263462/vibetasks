use anyhow::Result;
use std::path::Path;
use windows_registry::CURRENT_USER;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn line(exe: &Path, word: &str) -> String {
    format!("\"{}\" {word}", exe.display())
}

pub fn autostart(name: &str) -> bool {
    CURRENT_USER.open(KEY).and_then(|key| key.get_string(name)).is_ok()
}

pub fn set_autostart(name: &str, exe: Option<&Path>, word: &str) -> Result<()> {
    let key = CURRENT_USER.create(KEY)?;
    match exe {
        Some(exe) => key.set_string(name, line(exe, word))?,
        None if key.get_string(name).is_ok() => key.remove_value(name)?,
        None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_on_and_off() {
        let name = format!("VibeTasksTest{}", std::process::id());
        assert!(!autostart(&name));
        set_autostart(&name, Some(Path::new(r"C:\a b\x.exe")), "--quiet").unwrap();
        let kept = CURRENT_USER.open(KEY).unwrap().get_string(&name).unwrap();
        set_autostart(&name, None, "").unwrap();
        assert_eq!(kept, r#""C:\a b\x.exe" --quiet"#);
        assert!(!autostart(&name));
        set_autostart(&name, None, "").unwrap();
    }
}
