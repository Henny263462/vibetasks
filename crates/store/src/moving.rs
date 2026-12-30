use crate::book::Book;
use anyhow::Result;
use redb::{ReadableTable, TableDefinition, WriteTransaction};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use vibetasks_core::Id;
use vibetasks_core::plan::Frame;

type Old = TableDefinition<'static, u64, &'static [u8]>;

pub const SUBJECTS: Old = TableDefinition::new("subjects");
pub const TASKS: Old = TableDefinition::new("tasks");
pub const LESSONS: Old = TableDefinition::new("lessons");
pub const SINGLE: Old = TableDefinition::new("single");

fn drain<T: DeserializeOwned>(write: &WriteTransaction, table: Old, unread: &mut usize) -> Result<Vec<T>> {
    let mut table = write.open_table(table)?;
    let mut out = Vec::new();
    for row in table.extract_if(.., |_, value| serde_json::from_slice::<T>(value).is_ok())? {
        out.push(serde_json::from_slice(row?.1.value())?);
    }
    *unread += table.iter()?.count();
    Ok(out)
}

fn renew(book: &mut Book) {
    let (mut subjects, mut tasks, mut lessons) = (HashMap::new(), HashMap::new(), HashMap::new());
    let new = |known: &mut HashMap<Id, Id>, id: Id| if id.is_old() { *known.entry(id).or_insert_with(Id::fresh) } else { id };
    for subject in &mut book.subjects {
        subject.id = new(&mut subjects, subject.id);
    }
    for task in &mut book.tasks {
        (task.id, task.subject) = (new(&mut tasks, task.id), task.subject.map(|id| new(&mut subjects, id)));
    }
    for lesson in &mut book.lessons {
        (lesson.id, lesson.subject) = (new(&mut lessons, lesson.id), new(&mut subjects, lesson.subject));
    }
}

pub struct Moved {
    pub old: Book,
    pub new: Book,
    pub frame: Option<Frame>,
    pub unread: usize,
}

pub fn take(write: &WriteTransaction) -> Result<Moved> {
    let mut unread = 0;
    let (subjects, tasks) = (drain(write, SUBJECTS, &mut unread)?, drain(write, TASKS, &mut unread)?);
    let lessons = drain(write, LESSONS, &mut unread)?;
    let frame = drain::<Frame>(write, SINGLE, &mut unread)?.pop();
    let old = Book { subjects, tasks, lessons, lists: Vec::new(), frame: frame.clone().unwrap_or_default() };
    let mut new = old.clone();
    renew(&mut new);
    Ok(Moved { old, new, frame, unread })
}
