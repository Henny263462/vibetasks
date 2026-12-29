use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime;
use windows::UI::Notifications::{ScheduledToastNotification, ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::core::HSTRING;
use windows_registry::CURRENT_USER;

const ICON: &[u8] = include_bytes!("../assets/icon.png");
const EPOCH: i64 = 11_644_473_600;
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Bell {
    pub at: i64,
    pub title: String,
    pub note: String,
}

pub struct Home<'a> {
    pub id: &'a str,
    pub folder: &'a Path,
    pub exe: Option<&'a Path>,
}

impl Bell {
    fn tag(&self) -> String {
        let hash = Sha256::digest(format!("{}\n{}\n{}", self.at, self.title, self.note));
        hash.iter().take(8).map(|byte| format!("{byte:02x}")).collect()
    }
}

fn safe(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            letter if letter.is_control() => out.push(' '),
            letter => out.push(letter),
        }
    }
    out
}

fn face(bell: &Bell) -> String {
    format!(
        r#"<toast launch="vibetasks://open" activationType="protocol"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        safe(&bell.title),
        safe(&bell.note),
    )
}

fn toast(bell: &Bell) -> Result<ScheduledToastNotification> {
    let page = XmlDocument::new()?;
    page.LoadXml(&HSTRING::from(face(bell)))?;
    let when = DateTime { UniversalTime: (bell.at + EPOCH) * 10_000_000 };
    let toast = ScheduledToastNotification::CreateScheduledToastNotification(&page, when)?;
    toast.SetTag(&HSTRING::from(bell.tag()))?;
    Ok(toast)
}

fn register(home: &Home) -> Result<()> {
    let icon = home.folder.join("icon.png");
    if !icon.is_file() {
        std::fs::create_dir_all(home.folder)?;
        std::fs::write(&icon, ICON)?;
    }
    let key = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{}", home.id))?;
    key.set_string("DisplayName", "VibeTasks")?;
    key.set_string("IconUri", icon.to_string_lossy().as_ref())?;
    if let Some(exe) = home.exe {
        let key = CURRENT_USER.create(r"Software\Classes\vibetasks")?;
        key.set_string("", "URL:VibeTasks")?;
        key.set_string("URL Protocol", "")?;
        key.create(r"shell\open\command")?.set_string("", format!("\"{}\" \"%1\"", exe.display()))?;
    }
    Ok(())
}

pub fn forget(id: &str) -> Result<()> {
    CURRENT_USER.remove_tree(format!(r"Software\Classes\AppUserModelId\{id}"))?;
    Ok(())
}

fn is_known(id: &str) -> bool {
    CURRENT_USER.open(format!(r"Software\Classes\AppUserModelId\{id}")).is_ok()
}

fn greet(id: &str, notifier: &ToastNotifier) -> Result<()> {
    if notifier.Setting().is_ok() {
        return Ok(());
    }
    let page = XmlDocument::new()?;
    let text = r#"<toast><visual><binding template="ToastGeneric"><text>VibeTasks</text></binding></visual><audio silent="true"/></toast>"#;
    page.LoadXml(&HSTRING::from(text))?;
    let toast = ToastNotification::CreateToastNotification(&page)?;
    toast.SetSuppressPopup(true)?;
    toast.SetTag(&HSTRING::from("hello"))?;
    notifier.Show(&toast)?;
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if notifier.Setting().is_ok() {
            break;
        }
    }
    ToastNotificationManager::History()?.ClearWithId(&HSTRING::from(id))?;
    Ok(())
}

pub fn sync(home: &Home, bells: &[Bell]) -> Result<usize> {
    if bells.is_empty() && !is_known(home.id) {
        return Ok(0);
    }
    register(home)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(home.id))?;
    greet(home.id, &notifier)?;
    let wanted: HashSet<String> = bells.iter().map(Bell::tag).collect();
    let mut there = HashSet::new();
    for toast in notifier.GetScheduledToastNotifications()? {
        let tag = toast.Tag()?.to_string_lossy();
        if wanted.contains(&tag) {
            there.insert(tag);
        } else {
            notifier.RemoveFromSchedule(&toast)?;
        }
    }
    let mut next: Vec<&Bell> = bells.iter().filter(|bell| bell.at > now + 1).collect();
    next.sort_by_key(|bell| bell.at);
    for bell in next.into_iter().take(MOST) {
        if there.insert(bell.tag()) {
            notifier.AddToSchedule(&toast(bell)?)?;
        }
    }
    Ok(there.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_forgets() {
        let id = format!("VibeTasks.Test.{}", std::process::id());
        let folder = tempfile::tempdir().unwrap();
        let home = Home { id: &id, folder: folder.path(), exe: None };
        assert_eq!(sync(&home, &[]).unwrap(), 0);
        assert!(!is_known(&id));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let bell = |hours: i64, title: &str| Bell { at: now + hours * 3600, title: title.into(), note: "<a> & \"b\"".into() };
        let done = sync(&home, &[bell(5, "one"), bell(6, "two"), bell(-1, "past")]);
        let less = sync(&home, &[bell(5, "one")]);
        let none = sync(&home, &[]);
        forget(&id).unwrap();
        assert_eq!((done.unwrap(), less.unwrap(), none.unwrap()), (2, 1, 0));
        assert!(!is_known(&id));
    }
}
