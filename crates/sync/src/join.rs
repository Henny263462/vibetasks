use std::collections::HashMap;
use vibetasks_core::Id;
use vibetasks_core::model::{Lesson, Subject, Task};
use vibetasks_store::book::{Book, Change};

fn point(book: &Book, ids: &HashMap<Id, Id>) -> Vec<Change> {
    let own = book.tasks.iter().filter(|task| task.list.is_none());
    let tasks = own.filter_map(|task| {
        let subject = Some(*ids.get(&task.subject?)?);
        Some(Change::Task(Task { subject, ..task.clone() }))
    });
    let lessons = book.lessons.iter().filter_map(|lesson| Some(Change::Lesson(Lesson { subject: *ids.get(&lesson.subject)?, ..lesson.clone() })));
    tasks.chain(lessons).chain(ids.keys().map(|id| Change::NoSubject(*id))).collect()
}

pub fn twins(book: &Book) -> Vec<Change> {
    let mut first: HashMap<String, Id> = HashMap::new();
    let own: Vec<&Subject> = book.subjects.iter().filter(|subject| !subject.guest).collect();
    for subject in &own {
        let kept = first.entry(subject.name.trim().to_lowercase()).or_insert(subject.id);
        *kept = subject.id.min(*kept);
    }
    let double = own.iter().filter_map(|subject| {
        let kept = *first.get(&subject.name.trim().to_lowercase())?;
        (kept != subject.id).then_some((subject.id, kept))
    });
    let ids: HashMap<Id, Id> = double.collect();
    if ids.is_empty() { Vec::new() } else { point(book, &ids) }
}

pub fn join(book: &Book, theirs: &Book) -> Vec<Change> {
    let known = |name: &str| theirs.subjects.iter().find(|other| other.name.trim().to_lowercase() == name.trim().to_lowercase());
    let own = book.subjects.iter().filter(|subject| !subject.guest);
    let moved = own.filter_map(|subject| known(&subject.name).filter(|other| other.id != subject.id).map(|other| (subject.id, other.id)));
    let ids: HashMap<Id, Id> = moved.collect();
    let mut changes = point(book, &ids);
    let mut seen = book.clone();
    changes.iter().cloned().for_each(|change| seen.apply(change));
    for task in seen.tasks.iter().filter(|task| task.list.is_none() && theirs.task(task.id).is_none()) {
        let same = |other: &Task| other.title == task.title && other.subject == task.subject && other.due == task.due && other.kind == task.kind;
        let twin = theirs.tasks.iter().find(|other| same(other));
        let is_plain = twin.is_some_and(|twin| task.note.is_empty() || task.note == twin.note);
        if is_plain {
            changes.push(Change::NoTask(task.id));
        }
    }
    for lesson in seen.lessons.iter().filter(|lesson| theirs.lesson(lesson.id).is_none()) {
        if theirs.lessons.iter().any(|other| other.meets(lesson)) {
            changes.push(Change::NoLesson(lesson.id));
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(from: u128, names: &[&str], titles: &[(&str, u128)], hours: &[(u8, u128)]) -> Book {
        let mut book = Book::default();
        let subjects =
            names.iter().zip(1..).map(|(name, at)| Change::Subject(Subject { id: Id(from + at), name: (*name).into(), ..Subject::default() }));
        let tasks = titles.iter().zip(50..).map(|((title, subject), at)| {
            Change::Task(Task { id: Id(from + at), title: (*title).into(), subject: Some(Id(from + subject)), ..Task::default() })
        });
        let lessons = hours.iter().zip(80..).map(|((hour, subject), at)| {
            Change::Lesson(Lesson { id: Id(from + at), hour: *hour, long: 1, subject: Id(from + subject), ..Lesson::default() })
        });
        book.make(subjects.chain(tasks).chain(lessons).collect());
        book
    }

    #[test]
    fn two_devices_become_one_without_double_subjects() {
        let mut own = book(100, &["mathe", "Kunst"], &[("S. 42", 1), ("Bild", 2)], &[(0, 1), (1, 2)]);
        let theirs = book(500, &["Mathe"], &[("S. 42", 1)], &[(0, 1)]);
        let changes = join(&own, &theirs);
        own.make(changes);
        assert_eq!(own.subjects.iter().map(|subject| subject.id.0).collect::<Vec<_>>(), [102]);
        assert_eq!(own.tasks.iter().map(|task| (task.id.0, task.subject)).collect::<Vec<_>>(), [(151, Some(Id(102)))]);
        assert_eq!(own.lessons.iter().map(|lesson| lesson.id.0).collect::<Vec<_>>(), [181]);
    }

    #[test]
    fn twins_end_the_same_everywhere() {
        let mut both = book(100, &["Mathe"], &[("a", 1)], &[(0, 1)]);
        let other = book(500, &["mathe "], &[("b", 1)], &[(1, 1)]);
        both.subjects.extend(other.subjects);
        both.tasks.extend(other.tasks);
        both.lessons.extend(other.lessons);
        let changes = twins(&both);
        both.make(changes);
        assert_eq!((both.subjects.len(), both.tasks.len(), both.lessons.len()), (1, 2, 2));
        assert!(both.tasks.iter().all(|task| task.subject == Some(Id(101))) && both.lessons.iter().all(|lesson| lesson.subject == Id(101)));
        assert!(twins(&both).is_empty());
    }
}
