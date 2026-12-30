use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use vibetasks_update::Channel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub look: Look,
    pub accent: String,
    pub tone: String,
    pub language: Option<String>,
    pub side: bool,
    pub side_width: f32,
    pub place: Option<[f32; 4]>,
    pub full: bool,
    pub hotkey: bool,
    pub options: bool,
    pub background: bool,
    pub evening: i8,
    pub morning: i8,
    pub ahead: i32,
    pub updates: bool,
    pub channel: Option<Channel>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            look: Look::Light,
            accent: "#d9501c".into(),
            tone: "Slate".into(),
            language: None,
            side: true,
            side_width: 232.,
            place: None,
            full: false,
            hotkey: true,
            options: false,
            background: true,
            evening: 18,
            morning: 0,
            ahead: 3,
            updates: true,
            channel: None,
        }
    }
}

pub fn is_own() -> bool {
    std::env::var_os("VIBETASKS_HOME").is_none()
}

pub fn folder() -> PathBuf {
    match std::env::var_os("VIBETASKS_HOME") {
        Some(folder) => folder.into(),
        None => dirs::data_local_dir().unwrap_or_default().join("VibeTasks"),
    }
}

impl Saved {
    pub fn load() -> Self {
        std::fs::read(folder().join("settings.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    pub fn store(&self) {
        let data = serde_json::to_vec_pretty(self).unwrap_or_default();
        if let Err(error) = vibetasks_store::backup::write(&folder().join("settings.json"), &data) {
            eprintln!("{error:#}");
        }
    }
}
