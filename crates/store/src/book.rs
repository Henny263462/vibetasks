use serde::{Deserialize, Serialize};
use vibetasks_core::model::{Lesson, Subject, Task};
use vibetasks_core::plan::Frame;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub subjects: Vec<Subject>,
    pub tasks: Vec<Task>,
    pub lessons: Vec<Lesson>,
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Subject(Subject),
    Task(Task),
    Lesson(Lesson),
    Frame(Frame),
    NoSubject(u64),
    NoTask(u64),
    NoLesson(u64),
}

fn put<T>(list: &mut Vec<T>, item: T, id: impl Fn(&T) -> u64) {
    match list.iter_mut().find(|old| id(old) == id(&item)) {
        Some(old) => *old = item,
        None => list.push(item),
    }
}

impl Book {
    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Subject(subject) => put(&mut self.subjects, subject, |subject| subject.id),
            Change::Task(task) => put(&mut self.tasks, task, |task| task.id),
            Change::Lesson(lesson) => put(&mut self.lessons, lesson, |lesson| lesson.id),
            Change::Frame(frame) => self.frame = frame,
            Change::NoSubject(id) => self.subjects.retain(|subject| subject.id != id),
            Change::NoTask(id) => self.tasks.retain(|task| task.id != id),
            Change::NoLesson(id) => self.lessons.retain(|lesson| lesson.id != id),
        }
    }

    fn against(&self, change: &Change) -> Change {
        match change {
            Change::Subject(Subject { id, .. }) | Change::NoSubject(id) => {
                self.subject(*id).map_or(Change::NoSubject(*id), |subject| Change::Subject(subject.clone()))
            }
            Change::Task(Task { id, .. }) | Change::NoTask(id) => self.task(*id).map_or(Change::NoTask(*id), |task| Change::Task(task.clone())),
            Change::Lesson(Lesson { id, .. }) | Change::NoLesson(id) => {
                let old = self.lessons.iter().find(|lesson| lesson.id == *id);
                old.map_or(Change::NoLesson(*id), |lesson| Change::Lesson(lesson.clone()))
            }
            Change::Frame(_) => Change::Frame(self.frame.clone()),
        }
    }

    pub fn make(&mut self, changes: Vec<Change>) -> Vec<Change> {
        let mut back = Vec::new();
        for change in changes {
            back.push(self.against(&change));
            self.apply(change);
        }
        back.reverse();
        back
    }

    pub fn is_empty(&self) -> bool {
        self.subjects.is_empty() && self.tasks.is_empty() && self.lessons.is_empty()
    }

    pub fn last(&self) -> u64 {
        let subjects = self.subjects.iter().map(|subject| subject.id);
        let tasks = self.tasks.iter().map(|task| task.id);
        subjects.chain(tasks).chain(self.lessons.iter().map(|lesson| lesson.id)).max().unwrap_or(0)
    }

    pub fn subject(&self, id: u64) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.id == id)
    }

    pub fn task(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn drop_subject(&self, id: u64) -> Vec<Change> {
        let lessons = self.lessons.iter().filter(|lesson| lesson.subject == id).map(|lesson| Change::NoLesson(lesson.id));
        let tasks = self.tasks.iter().filter(|task| task.subject == Some(id)).map(|task| Change::Task(Task { subject: None, ..task.clone() }));
        lessons.chain(tasks).chain([Change::NoSubject(id)]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_change_can_be_taken_back() {
        let mut book = Book {
            subjects: vec![Subject { id: 1, name: "Mathe".into(), ..Subject::default() }],
            tasks: vec![Task { id: 2, subject: Some(1), ..Task::default() }],
            lessons: vec![Lesson { id: 3, subject: 1, long: 1, ..Lesson::default() }],
            ..Book::default()
        };
        let old = book.clone();
        let mut changes = book.drop_subject(1);
        changes.push(Change::Task(Task { id: 9, title: "new".into(), ..Task::default() }));
        changes.push(Change::Frame(Frame { weekend: true, ..Frame::default() }));
        let back = book.make(changes);
        assert!(book.subjects.is_empty() && book.lessons.is_empty() && book.tasks[0].subject.is_none());
        book.make(back);
        assert_eq!(book, old);
    }
}
