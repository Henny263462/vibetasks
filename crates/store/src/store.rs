use crate::backup;
use crate::book::{Book, Change};
use crate::moving;
use anyhow::{Context, Result};
use redb::{Database, DatabaseError, ReadableDatabase, ReadableTable, StorageError, TableDefinition, WriteTransaction};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use vibetasks_core::Id;
use vibetasks_lang::t;

type Items = TableDefinition<'static, u128, &'static [u8]>;
type Facts = TableDefinition<'static, &'static str, &'static [u8]>;
pub type Fields = Map<String, Value>;
pub type Rows = BTreeMap<String, Fields>;
pub type Base = BTreeMap<Id, Rows>;

const FILE: &str = "tasks.redb";
const SUBJECTS: Items = TableDefinition::new("subject");
const TASKS: Items = TableDefinition::new("task");
const LESSONS: Items = TableDefinition::new("lesson");
const LISTS: Items = TableDefinition::new("list");
const FACTS: Facts = TableDefinition::new("fact");
const BASE: Facts = TableDefinition::new("base");
const FRAME: &str = "frame";
const BOND: &str = "bond";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    pub person: String,
    pub book: Option<Id>,
}

pub struct Store {
    data: Database,
    folder: PathBuf,
    pub veiled: BTreeSet<Id>,
}

pub struct Opened {
    pub store: Store,
    pub book: Book,
    pub bond: Bond,
    pub base: Base,
    pub broken: Option<PathBuf>,
    pub unread: usize,
}

fn is_broken(error: &DatabaseError) -> bool {
    match error {
        DatabaseError::Storage(StorageError::Corrupted(_)) | DatabaseError::RepairAborted => true,
        DatabaseError::Storage(StorageError::Io(error)) => matches!(error.kind(), ErrorKind::InvalidData | ErrorKind::UnexpectedEof),
        _ => false,
    }
}

fn aside(path: &Path) -> Result<PathBuf> {
    let name = |count| path.with_file_name(format!("tasks-broken-{count}.redb"));
    let kept = (1..).map(name).find(|path| !path.exists()).context("name")?;
    std::fs::rename(path, &kept)?;
    Ok(kept)
}

fn items<T: DeserializeOwned>(data: &Database, table: Items, veiled: &mut BTreeSet<Id>) -> Result<Vec<T>> {
    let mut out = Vec::new();
    for row in data.begin_read()?.open_table(table)?.iter()? {
        let (id, value) = row?;
        match serde_json::from_slice(value.value()) {
            Ok(item) => out.push(item),
            Err(_) => drop(veiled.insert(Id(id.value()))),
        }
    }
    Ok(out)
}

fn fact<T: DeserializeOwned>(data: &Database, name: &str) -> Result<Option<T>> {
    let table = data.begin_read()?.open_table(FACTS)?;
    let found = table.get(name)?;
    Ok(found.and_then(|value| serde_json::from_slice(value.value()).ok()))
}

fn base(data: &Database) -> Result<Base> {
    let mut out = Base::new();
    for row in data.begin_read()?.open_table(BASE)?.iter()? {
        let (name, value) = row?;
        let Some((space, key)) = name.value().split_once('/') else { continue };
        if let (Some(space), Ok(fields)) = (Id::read(space), serde_json::from_slice(value.value())) {
            out.entry(space).or_default().insert(key.to_owned(), fields);
        }
    }
    Ok(out)
}

fn upgrade(data: &Database, folder: &Path) -> Result<usize> {
    let write = data.begin_write()?;
    for table in [SUBJECTS, TASKS, LESSONS, LISTS] {
        write.open_table(table)?;
    }
    write.open_table(BASE)?;
    let is_new = write.open_table(FACTS)?.get(FRAME)?.is_none();
    let moved = moving::take(&write)?;
    if !moved.old.is_empty() {
        backup::before(folder, "before-new-ids", &moved.old, jiff::ZonedDateTime::now().date())?;
    }
    for change in changes(moved.new) {
        put(&write, &change)?;
    }
    if let Some(frame) = moved.frame.filter(|_| is_new) {
        put(&write, &Change::Frame(frame))?;
    }
    write.commit()?;
    Ok(moved.unread)
}

fn changes(book: Book) -> impl Iterator<Item = Change> {
    let subjects = book.subjects.into_iter().map(Change::Subject);
    subjects.chain(book.tasks.into_iter().map(Change::Task)).chain(book.lessons.into_iter().map(Change::Lesson))
}

pub fn open(folder: &Path) -> Result<Opened> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(FILE);
    let (data, broken) = match Database::create(&path) {
        Ok(data) => (data, None),
        Err(DatabaseError::DatabaseAlreadyOpen) => anyhow::bail!(t("Another program is using the file.")),
        Err(error) if is_broken(&error) => {
            let kept = aside(&path)?;
            (Database::create(&path)?, Some(kept))
        }
        Err(error) => return Err(error.into()),
    };
    let old = upgrade(&data, folder)?;
    let mut veiled = BTreeSet::new();
    let mut book = Book {
        subjects: items(&data, SUBJECTS, &mut veiled)?,
        tasks: items(&data, TASKS, &mut veiled)?,
        lessons: items(&data, LESSONS, &mut veiled)?,
        lists: items(&data, LISTS, &mut veiled)?,
        frame: fact(&data, FRAME)?.unwrap_or_default(),
    };
    book.settle();
    let (bond, base, unread) = (fact(&data, BOND)?.unwrap_or_default(), base(&data)?, old + veiled.len());
    Ok(Opened { store: Store { data, folder: folder.to_owned(), veiled }, book, bond, base, broken, unread })
}

fn put(write: &WriteTransaction, change: &Change) -> Result<()> {
    let set = |table: Items, id: Id, item: serde_json::Result<Vec<u8>>| -> Result<()> {
        write.open_table(table)?.insert(id.0, item?.as_slice())?;
        Ok(())
    };
    let cut = |table: Items, id: Id| -> Result<()> {
        write.open_table(table)?.remove(id.0)?;
        Ok(())
    };
    match change {
        Change::Subject(subject) => set(SUBJECTS, subject.id, serde_json::to_vec(subject)),
        Change::Task(task) => set(TASKS, task.id, serde_json::to_vec(task)),
        Change::Lesson(lesson) => set(LESSONS, lesson.id, serde_json::to_vec(lesson)),
        Change::List(list) => set(LISTS, list.id, serde_json::to_vec(list)),
        Change::Frame(frame) => {
            write.open_table(FACTS)?.insert(FRAME, serde_json::to_vec(frame)?.as_slice())?;
            Ok(())
        }
        Change::NoSubject(id) => cut(SUBJECTS, *id),
        Change::NoTask(id) => cut(TASKS, *id),
        Change::NoLesson(id) => cut(LESSONS, *id),
        Change::NoList(id) => cut(LISTS, *id),
    }
}

impl Store {
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn write(&self, changes: &[Change]) -> Result<()> {
        let write = self.data.begin_write()?;
        changes.iter().try_for_each(|change| put(&write, change))?;
        write.commit()?;
        Ok(())
    }

    pub fn bind(&self, bond: &Bond) -> Result<()> {
        let write = self.data.begin_write()?;
        write.open_table(FACTS)?.insert(BOND, serde_json::to_vec(bond)?.as_slice())?;
        write.commit()?;
        Ok(())
    }

    pub fn agree(&self, changes: &[Change], space: Id, old: &Rows, new: &Rows) -> Result<()> {
        let fresh: Vec<_> = new.iter().filter(|(key, fields)| old.get(*key) != Some(*fields)).collect();
        let gone: Vec<_> = old.keys().filter(|key| !new.contains_key(*key)).collect();
        if changes.is_empty() && fresh.is_empty() && gone.is_empty() {
            return Ok(());
        }
        let write = self.data.begin_write()?;
        changes.iter().try_for_each(|change| put(&write, change))?;
        {
            let mut table = write.open_table(BASE)?;
            for (key, fields) in fresh {
                table.insert(format!("{space}/{key}").as_str(), serde_json::to_vec(fields)?.as_slice())?;
            }
            for key in gone {
                table.remove(format!("{space}/{key}").as_str())?;
            }
        }
        write.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
