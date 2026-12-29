use crate::book::{Book, Change};
use anyhow::{Context, Result};
use redb::{Database, DatabaseError, ReadableDatabase, ReadableTable, StorageError, TableDefinition, WriteTransaction};
use serde::{Serialize, de::DeserializeOwned};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use vibetasks_lang::t;

type Rows = TableDefinition<'static, u64, &'static [u8]>;

const FILE: &str = "tasks.redb";
const SUBJECTS: Rows = TableDefinition::new("subjects");
const TASKS: Rows = TableDefinition::new("tasks");
const LESSONS: Rows = TableDefinition::new("lessons");
const SINGLE: Rows = TableDefinition::new("single");
const FRAME: u64 = 1;

pub struct Store {
    data: Database,
    last: u64,
}

pub struct Opened {
    pub store: Store,
    pub book: Book,
    pub broken: Option<PathBuf>,
    pub unread: usize,
}

struct Reader {
    last: u64,
    unread: usize,
}

impl Reader {
    fn rows<T: DeserializeOwned>(&mut self, data: &Database, table: Rows) -> Result<Vec<T>> {
        let read = data.begin_read()?;
        let mut out = Vec::new();
        for row in read.open_table(table)?.iter()? {
            let (id, value) = row?;
            self.last = self.last.max(id.value());
            match serde_json::from_slice(value.value()) {
                Ok(item) => out.push(item),
                Err(_) => self.unread += 1,
            }
        }
        Ok(out)
    }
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
    let write = data.begin_write()?;
    for table in [SUBJECTS, TASKS, LESSONS, SINGLE] {
        write.open_table(table)?;
    }
    write.commit()?;
    let mut reader = Reader { last: 0, unread: 0 };
    let book = Book {
        subjects: reader.rows(&data, SUBJECTS)?,
        tasks: reader.rows(&data, TASKS)?,
        lessons: reader.rows(&data, LESSONS)?,
        frame: reader.rows(&data, SINGLE)?.pop().unwrap_or_default(),
    };
    Ok(Opened { store: Store { data, last: reader.last }, book, broken, unread: reader.unread })
}

fn put(write: &WriteTransaction, table: Rows, id: u64, item: &impl Serialize) -> Result<()> {
    write.open_table(table)?.insert(id, serde_json::to_vec(item)?.as_slice())?;
    Ok(())
}

fn cut(write: &WriteTransaction, table: Rows, id: u64) -> Result<()> {
    write.open_table(table)?.remove(id)?;
    Ok(())
}

impl Store {
    pub fn fresh(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    pub fn write(&self, changes: &[Change]) -> Result<()> {
        let write = self.data.begin_write()?;
        for change in changes {
            match change {
                Change::Subject(subject) => put(&write, SUBJECTS, subject.id, subject)?,
                Change::Task(task) => put(&write, TASKS, task.id, task)?,
                Change::Lesson(lesson) => put(&write, LESSONS, lesson.id, lesson)?,
                Change::Frame(frame) => put(&write, SINGLE, FRAME, frame)?,
                Change::NoSubject(id) => cut(&write, SUBJECTS, *id)?,
                Change::NoTask(id) => cut(&write, TASKS, *id)?,
                Change::NoLesson(id) => cut(&write, LESSONS, *id)?,
            }
        }
        write.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
