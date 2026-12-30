use crate::book::{Book, Change};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::HashMap;
use vibetasks_core::Id;
use vibetasks_core::model::{Lesson, Subject, Task};

#[derive(Clone, Debug, PartialEq)]
pub struct Undo(Vec<(Change, Change)>);

type Fields = Map<String, Value>;

fn fields(item: &impl Serialize) -> Fields {
    match serde_json::to_value(item) {
        Ok(Value::Object(fields)) => fields,
        _ => Fields::new(),
    }
}

fn blend<T: Serialize + DeserializeOwned + Clone>(made: &T, old: &T, now: &T) -> T {
    let (made, mut out) = (fields(made), fields(now));
    out.extend(fields(old).into_iter().filter(|(name, value)| made.get(name) != Some(value)));
    serde_json::from_value(Value::Object(out)).unwrap_or_else(|_| old.clone())
}

impl Book {
    fn adopt(&self, id: Id, new: &mut HashMap<Id, Id>, out: &mut Vec<Change>) -> Id {
        let Some(guest) = self.subject(id).filter(|subject| subject.guest) else { return id };
        *new.entry(id).or_insert_with(|| {
            let id = Id::fresh();
            out.push(Change::Subject(Subject { id, guest: false, ..guest.clone() }));
            id
        })
    }

    pub fn ready(&self, changes: Vec<Change>) -> Vec<Change> {
        let (mut new, mut out) = (HashMap::new(), Vec::new());
        for change in changes {
            let change = match change {
                Change::Subject(subject) if self.subject(subject.id).is_some_and(|own| own.guest) => {
                    let id = Id::fresh();
                    new.insert(subject.id, id);
                    Change::Subject(Subject { id, guest: false, ..subject })
                }
                Change::Task(task) if task.list.is_some() => {
                    let old = self.task(task.id);
                    let kept = old.is_some_and(|old| old.list.is_some() && old.subject == task.subject);
                    let named = |id| {
                        let fresh =
                            out.iter().find_map(|change| if let Change::Subject(own) = change { (own.id == id).then_some(own) } else { None });
                        self.subject(id).or(fresh)
                    };
                    let subject = task.subject.and_then(named).map(|subject| (subject.name.clone(), subject.color.clone()));
                    let is_lost = task.subject.is_some() && subject.is_none();
                    let (label, paint) = subject.unwrap_or_default();
                    Change::Task(if kept || is_lost { task } else { Task { label, paint, ..task } })
                }
                Change::Task(task) => {
                    let subject = task.subject.map(|id| self.adopt(id, &mut new, &mut out));
                    Change::Task(Task { subject, label: String::new(), paint: String::new(), hidden: false, ..task })
                }
                Change::Lesson(lesson) => {
                    let subject = self.adopt(lesson.subject, &mut new, &mut out);
                    Change::Lesson(Lesson { subject, ..lesson })
                }
                other => other,
            };
            out.push(change);
        }
        out
    }

    pub fn undo(&self, changes: &[Change]) -> Undo {
        let mut seen = self.clone();
        let mut pairs = Vec::new();
        for change in changes {
            pairs.push((change.clone(), seen.against(change)));
            seen.apply(change.clone());
        }
        pairs.reverse();
        Undo(pairs)
    }

    pub fn back(&self, undo: Undo) -> Vec<Change> {
        let step = |(made, old): (Change, Change)| match (&made, &old, self.against(&made)) {
            (Change::Task(made), Change::Task(old), Change::Task(now)) => Some(Change::Task(blend(made, old, &now))),
            (Change::Lesson(made), Change::Lesson(old), Change::Lesson(now)) => Some(Change::Lesson(blend(made, old, &now))),
            (Change::Subject(made), Change::Subject(old), Change::Subject(now)) => Some(Change::Subject(blend(made, old, &now))),
            (Change::Task(_), Change::Task(_), _) | (Change::Lesson(_), Change::Lesson(_), _) | (Change::Subject(_), Change::Subject(_), _) => None,
            _ => Some(old),
        };
        undo.0.into_iter().filter_map(step).collect()
    }
}
