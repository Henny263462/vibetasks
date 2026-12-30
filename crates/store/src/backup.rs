use crate::book::Book;
use anyhow::{Context, Result};
use jiff::civil::Date;
use std::io::Write;
use std::path::{Path, PathBuf};
use vibetasks_lang::t;

const KEEP: usize = 7;

pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = path.with_added_extension("part");
    let mut file = std::fs::File::create(&part)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(&part, path)?;
    Ok(())
}

pub fn save(path: &Path, book: &Book) -> Result<()> {
    write(path, &serde_json::to_vec_pretty(book)?)
}

pub fn before(folder: &Path, what: &str, book: &Book, today: Date) -> Result<()> {
    let name = |count| folder.join("backup").join(format!("{what}-{today}-{count}.json"));
    match (1..).map(name).find(|path| !path.exists()) {
        Some(path) => save(&path, book),
        None => Ok(()),
    }
}

pub fn load(path: &Path) -> Result<Book> {
    let data = std::fs::read(path)?;
    let value: serde_json::Value = serde_json::from_slice(&data).context(t("This is not a backup of VibeTasks."))?;
    anyhow::ensure!(value.get("tasks").is_some_and(|tasks| tasks.is_array()), t("This is not a backup of VibeTasks."));
    serde_json::from_value(value).context(t("This is not a backup of VibeTasks."))
}

fn days(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let day = |path: &PathBuf| {
        path.extension().is_some_and(|end| end == "json") && path.file_stem().is_some_and(|name| name.to_string_lossy().parse::<Date>().is_ok())
    };
    let mut days: Vec<_> = entries.filter(day).collect();
    days.sort();
    days
}

pub fn daily(folder: &Path, book: &Book, today: Date) -> Result<()> {
    let folder = folder.join("backup");
    let path = folder.join(format!("{today}.json"));
    if book.is_empty() || path.exists() {
        return Ok(());
    }
    save(&path, book)?;
    let days = days(&folder);
    for old in days.iter().take(days.len().saturating_sub(KEEP)) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use vibetasks_core::Id;
    use vibetasks_core::model::Task;

    #[test]
    fn keeps_the_last_seven_days() {
        let folder = tempfile::tempdir().unwrap();
        let book = Book { tasks: vec![Task { id: Id(1), title: "a".into(), ..Task::default() }], ..Book::default() };
        daily(folder.path(), &Book::default(), date(2026, 1, 1)).unwrap();
        for day in 1..=10 {
            daily(folder.path(), &book, date(2026, 1, day)).unwrap();
        }
        std::fs::write(folder.path().join("backup/mine.json"), "{}").unwrap();
        daily(folder.path(), &book, date(2026, 1, 11)).unwrap();
        let days = days(&folder.path().join("backup"));
        assert_eq!((days.len(), load(&days[0]).unwrap()), (7, book));
        assert!(days[0].ends_with("2026-01-05.json"));
        assert!(load(&folder.path().join("backup/mine.json")).is_err());
    }
}
