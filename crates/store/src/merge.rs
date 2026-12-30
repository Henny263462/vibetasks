use crate::book::{Book, Change};
use std::collections::HashMap;
use vibetasks_core::Id;
use vibetasks_core::model::{Lesson, Subject, Task};

pub fn merge(book: &Book, other: Book, mut fresh: impl FnMut() -> Id) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut ids = HashMap::new();
    for subject in other.subjects.into_iter().filter(|subject| !subject.guest) {
        let there = book.subjects.iter().find(|own| own.name.to_lowercase() == subject.name.to_lowercase());
        let id = there.map_or_else(&mut fresh, |own| own.id);
        ids.insert(subject.id, id);
        if there.is_none() {
            changes.push(Change::Subject(Subject { id, ..subject }));
        }
    }
    for task in other.tasks {
        let subject = task.subject.and_then(|id| ids.get(&id)).copied();
        let same = |own: &Task| own.title == task.title && own.subject == subject && own.due == task.due && own.kind == task.kind;
        if !book.tasks.iter().any(same) {
            changes.push(Change::Task(Task { id: fresh(), subject, list: None, hidden: false, label: String::new(), paint: String::new(), ..task }));
        }
    }
    let mut lessons = book.lessons.clone();
    for lesson in other.lessons {
        let Some(subject) = ids.get(&lesson.subject).copied() else { continue };
        let lesson = Lesson { subject, ..lesson };
        if !lessons.iter().any(|own| own.meets(&lesson)) {
            let lesson = Lesson { id: fresh(), ..lesson };
            lessons.push(lesson.clone());
            changes.push(Change::Lesson(lesson));
        }
    }
    if book.lessons.is_empty() && lessons.len() > book.lessons.len() && other.frame != book.frame {
        changes.push(Change::Frame(other.frame));
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_import_changes_nothing() {
        let subject = |id, name: &str| Subject { id: Id(id), name: name.into(), ..Subject::default() };
        let mut book = Book { subjects: vec![subject(1, "Mathe")], ..Book::default() };
        let other = Book {
            subjects: vec![subject(1, "Latein"), subject(2, "mathe")],
            tasks: vec![Task { id: Id(3), title: "S. 42".into(), subject: Some(Id(2)), ..Task::default() }],
            lessons: vec![Lesson { id: Id(4), subject: Id(1), long: 1, ..Lesson::default() }],
            ..Book::default()
        };
        let mut last = 1;
        let mut fresh = || {
            last += 1;
            Id(last)
        };
        let changes = merge(&book, other.clone(), &mut fresh);
        assert_eq!(changes.len(), 3);
        changes.into_iter().for_each(|change| book.apply(change));
        assert_eq!((book.tasks[0].subject, book.lessons[0].subject), (Some(Id(1)), Id(2)));
        assert!(merge(&book, other, &mut fresh).is_empty());
    }
}
