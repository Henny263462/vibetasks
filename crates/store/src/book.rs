use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use vibetasks_core::Id;
use vibetasks_core::model::{Lesson, List, Subject, Task};
use vibetasks_core::plan::Frame;
use vibetasks_core::subjects::of;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub subjects: Vec<Subject>,
    pub tasks: Vec<Task>,
    pub lessons: Vec<Lesson>,
    pub lists: Vec<List>,
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Subject(Subject),
    Task(Task),
    Lesson(Lesson),
    List(List),
    Frame(Frame),
    NoSubject(Id),
    NoTask(Id),
    NoLesson(Id),
    NoList(Id),
}

fn put<T>(list: &mut Vec<T>, item: T, id: impl Fn(&T) -> Id) {
    match list.iter_mut().find(|old| id(old) == id(&item)) {
        Some(old) => *old = item,
        None => list.push(item),
    }
}

fn guest(name: &str) -> Id {
    let mut hash = DefaultHasher::new();
    name.to_lowercase().hash(&mut hash);
    Id(u128::from(hash.finish()) << 64 | 1)
}

impl Book {
    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Subject(subject) => put(&mut self.subjects, subject, |subject| subject.id),
            Change::Task(task) => put(&mut self.tasks, task, |task| task.id),
            Change::Lesson(lesson) => put(&mut self.lessons, lesson, |lesson| lesson.id),
            Change::List(list) => put(&mut self.lists, list, |list| list.id),
            Change::Frame(frame) => self.frame = frame,
            Change::NoSubject(id) => self.subjects.retain(|subject| subject.id != id),
            Change::NoTask(id) => self.tasks.retain(|task| task.id != id),
            Change::NoLesson(id) => self.lessons.retain(|lesson| lesson.id != id),
            Change::NoList(id) => self.lists.retain(|list| list.id != id),
        }
    }

    pub fn against(&self, change: &Change) -> Change {
        match change {
            Change::Subject(Subject { id, .. }) | Change::NoSubject(id) => {
                self.subject(*id).map_or(Change::NoSubject(*id), |subject| Change::Subject(subject.clone()))
            }
            Change::Task(Task { id, .. }) | Change::NoTask(id) => self.task(*id).map_or(Change::NoTask(*id), |task| Change::Task(task.clone())),
            Change::Lesson(Lesson { id, .. }) | Change::NoLesson(id) => {
                self.lesson(*id).map_or(Change::NoLesson(*id), |lesson| Change::Lesson(lesson.clone()))
            }
            Change::List(List { id, .. }) | Change::NoList(id) => self.list(*id).map_or(Change::NoList(*id), |list| Change::List(list.clone())),
            Change::Frame(_) => Change::Frame(self.frame.clone()),
        }
    }

    pub fn make(&mut self, changes: Vec<Change>) {
        changes.into_iter().for_each(|change| self.apply(change));
        self.settle();
    }

    pub fn settle(&mut self) {
        self.subjects.retain(|subject| !subject.guest);
        for at in 0..self.tasks.len() {
            let task = &self.tasks[at];
            if task.list.is_none() {
                continue;
            }
            let (label, paint) = (task.label.clone(), task.paint.clone());
            let subject = if label.is_empty() { None } else { self.named(&label).map(|own| own.id).or_else(|| Some(guest(&label))) };
            if let Some(id) = subject.filter(|id| self.subject(*id).is_none()) {
                self.subjects.push(Subject { id, name: label, color: paint, guest: true });
            }
            self.tasks[at].subject = subject;
        }
        self.subjects.sort_by_cached_key(|subject| (subject.name.to_lowercase(), subject.id));
        self.lists.sort_by_cached_key(|list| (list.name.to_lowercase(), list.id));
        self.tasks.sort_by_key(|task| (task.made, task.id));
    }

    pub fn named(&self, name: &str) -> Option<&Subject> {
        let wanted = name.trim().to_lowercase();
        let same = |subject: &&Subject| subject.name.to_lowercase() == wanted;
        let alike = |subject: &&Subject| of(&subject.name).zip(of(name)).is_some_and(|(own, other)| own.name == other.name);
        self.subjects.iter().find(same).or_else(|| self.subjects.iter().find(alike))
    }

    pub fn is_empty(&self) -> bool {
        self.subjects.is_empty() && self.tasks.is_empty() && self.lessons.is_empty()
    }

    pub fn subject(&self, id: Id) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.id == id)
    }

    pub fn task(&self, id: Id) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn lesson(&self, id: Id) -> Option<&Lesson> {
        self.lessons.iter().find(|lesson| lesson.id == id)
    }

    pub fn list(&self, id: Id) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }

    pub fn may_edit(&self, task: &Task) -> bool {
        task.list.and_then(|id| self.list(id)).is_none_or(List::may_edit)
    }

    pub fn drop_subject(&self, id: Id) -> Vec<Change> {
        let lessons = self.lessons.iter().filter(|lesson| lesson.subject == id).map(|lesson| Change::NoLesson(lesson.id));
        let own = self.tasks.iter().filter(|task| task.subject == Some(id) && task.list.is_none());
        let tasks = own.map(|task| Change::Task(Task { subject: None, ..task.clone() }));
        lessons.chain(tasks).chain([Change::NoSubject(id)]).collect()
    }

    pub fn drop_list(&self, id: Id) -> Vec<Change> {
        let tasks = self.tasks.iter().filter(|task| task.list == Some(id)).map(|task| Change::NoTask(task.id));
        tasks.chain([Change::NoList(id)]).collect()
    }
}

#[cfg(test)]
mod tests;
