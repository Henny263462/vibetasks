use crate::days::shift;
use crate::id::Id;
use crate::model::{Kind, Task};
use jiff::civil::{Date, DateTime};
use std::collections::BTreeMap;

const USUAL: i8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    pub evening: i8,
    pub morning: i8,
    pub ahead: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub at: DateTime,
    pub away: i32,
    pub tasks: Vec<Id>,
}

pub fn rings(tasks: &[Task], wish: Wish, now: DateTime) -> Vec<Ring> {
    let mut days: BTreeMap<Date, (Vec<Id>, Vec<Id>)> = BTreeMap::new();
    for task in tasks.iter().filter(|task| task.done.is_none()) {
        let Some(due) = task.due else { continue };
        let (all, exams) = days.entry(due).or_default();
        all.push(task.id);
        if task.kind == Kind::Exam {
            exams.push(task.id);
        }
    }
    let mut out = Vec::new();
    for (due, (all, exams)) in days {
        let evening = if wish.evening > 0 { wish.evening } else { USUAL };
        let plans = [
            (wish.ahead > 1, wish.ahead, evening, exams),
            (wish.evening > 0, 1, wish.evening, all.clone()),
            (wish.morning > 0, 0, wish.morning, all),
        ];
        for (on, away, hour, tasks) in plans {
            let at = shift(due, -away).at(hour, 0, 0, 0);
            if on && !tasks.is_empty() && at > now {
                out.push(Ring { at, away, tasks });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn rings_before_a_task_and_long_before_an_exam() {
        let task = |id, kind, day| Task { id: Id(id), kind, due: Some(date(2027, 1, day)), ..Task::default() };
        let tasks = [
            task(1, Kind::Task, 8),
            task(2, Kind::Exam, 8),
            task(3, Kind::Task, 5),
            Task { done: Some(date(2027, 1, 4).at(8, 0, 0, 0)), ..task(4, Kind::Task, 8) },
        ];
        let now = date(2027, 1, 4).at(19, 0, 0, 0);
        let found = rings(&tasks, Wish { evening: 18, morning: 7, ahead: 3 }, now);
        let brief: Vec<_> = found.iter().map(|ring| (ring.at.day(), ring.at.hour(), ring.away, ring.tasks.len())).collect();
        assert_eq!(brief, [(5, 7, 0, 1), (5, 18, 3, 1), (7, 18, 1, 2), (8, 7, 0, 2)]);
        assert!(rings(&tasks, Wish { evening: 0, morning: 0, ahead: 0 }, now).is_empty());
    }
}
