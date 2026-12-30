use crate::deal::id_of;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use vibetasks_core::Id;
use vibetasks_core::model::Task;
use vibetasks_store::book::{Book, Change};
use vibetasks_store::{Fields, Rows};

pub const TABLES: &[&str] = &["subjects", "tasks", "lessons", "frame", "ticks"];
const FRAME: &str = "frame/00000000000000000000000000000000";
const PRIVATE: &[&str] = &["id", "list", "label", "paint", "hidden"];
const SHARED: &[&str] = &["id", "list", "subject", "done", "hidden"];
const TICK: &[&str] = &["done", "hidden"];

fn fields(item: &impl Serialize) -> Fields {
    match serde_json::to_value(item) {
        Ok(Value::Object(fields)) => fields,
        _ => Fields::new(),
    }
}

fn without(item: &impl Serialize, names: &[&str]) -> Fields {
    let mut fields = fields(item);
    fields.retain(|name, _| !names.contains(&name.as_str()));
    fields
}

pub fn rows(book: &Book, list: Option<Id>) -> Rows {
    let own = book.tasks.iter().filter(|task| task.list == list);
    let tasks = own.map(|task| (format!("tasks/{}", task.id), without(task, if list.is_some() { SHARED } else { PRIVATE })));
    if list.is_some() {
        return tasks.collect();
    }
    let subjects = book.subjects.iter().filter(|subject| !subject.guest);
    let subjects = subjects.map(|subject| (format!("subjects/{}", subject.id), without(subject, &["id"])));
    let lessons = book.lessons.iter().map(|lesson| (format!("lessons/{}", lesson.id), without(lesson, &["id"])));
    let ticked = book.tasks.iter().filter(|task| task.list.is_some() && (task.done.is_some() || task.hidden));
    let ticks = ticked.map(|task| {
        let mut fields = fields(task);
        fields.retain(|name, _| TICK.contains(&name.as_str()));
        (format!("ticks/{}", task.id), fields)
    });
    tasks.chain(subjects).chain(lessons).chain(ticks).chain([(FRAME.to_owned(), fields(&book.frame))]).collect()
}

fn mix<T: Serialize + DeserializeOwned + Default>(old: Option<&T>, new: &Fields) -> Option<T> {
    let mut all = old.map_or_else(|| fields(&T::default()), fields);
    all.extend(new.clone());
    serde_json::from_value(Value::Object(all)).ok()
}

pub fn take(book: &Book, list: Option<Id>, rows: &Rows) -> Vec<Change> {
    let one = |(key, new): (&String, &Fields)| {
        let (table, id) = (key.split_once('/')?.0, id_of(key)?);
        Some(match table {
            "subjects" => Change::Subject(vibetasks_core::model::Subject { id, ..mix(book.subject(id), new)? }),
            "lessons" => Change::Lesson(vibetasks_core::model::Lesson { id, ..mix(book.lesson(id), new)? }),
            "frame" => Change::Frame(mix(Some(&book.frame), new)?),
            "tasks" => Change::Task(Task { id, list, ..mix(book.task(id), new)? }),
            "ticks" => Change::Task(mix(Some(book.task(id).filter(|task| task.list.is_some())?), new)?),
            _ => return None,
        })
    };
    rows.iter().filter_map(one).collect()
}

pub fn gone(book: &Book, keys: &[String]) -> Vec<Change> {
    let one = |key: &String| {
        let id = id_of(key)?;
        Some(match key.split_once('/')?.0 {
            "subjects" => Change::NoSubject(id),
            "lessons" => Change::NoLesson(id),
            "tasks" => Change::NoTask(id),
            "ticks" => Change::Task(Task { done: None, hidden: false, ..book.task(id)?.clone() }),
            _ => return None,
        })
    };
    keys.iter().filter_map(one).collect()
}

pub fn whole(rows: &Rows) -> Book {
    let mut book = Book::default();
    let changes = take(&book, None, rows);
    book.make(changes);
    book
}

pub fn frame_key() -> &'static str {
    FRAME
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibetasks_core::model::{Kind, List, Subject};

    #[test]
    fn a_book_survives_the_way_through_rows() {
        let (list, subject) = (Id::fresh(), Id::fresh());
        let done = Some(vibetasks_core::Date::constant(2027, 1, 4).at(8, 0, 0, 0));
        let own = Task { id: Id::fresh(), title: "a".into(), subject: Some(subject), kind: Kind::Exam, ..Task::default() };
        let other = Task { id: Id::fresh(), title: "b".into(), list: Some(list), label: "Kunst".into(), done, ..Task::default() };
        let mut book = Book::default();
        book.make(vec![
            Change::Subject(Subject { id: subject, name: "Mathe".into(), ..Subject::default() }),
            Change::List(List { id: list, ..List::default() }),
            Change::Task(own.clone()),
            Change::Task(other.clone()),
        ]);
        let (private, shared) = (rows(&book, None), rows(&book, Some(list)));
        assert_eq!((private.len(), shared.len()), (4, 1));
        assert!(shared.values().all(|fields| !fields.contains_key("done") && !fields.contains_key("subject")));
        let mut copy = whole(&private);
        copy.make(take(&copy, Some(list), &shared));
        assert_eq!(copy.task(other.id).unwrap().done, None);
        copy.make(take(&copy, None, &private));
        assert_eq!((copy.task(own.id), copy.task(other.id)), (book.task(own.id), book.task(other.id)));
        copy.make(gone(&copy, &[format!("ticks/{}", other.id), format!("tasks/{}", own.id)]));
        assert!(copy.task(own.id).is_none() && copy.task(other.id).unwrap().done.is_none());
    }
}
