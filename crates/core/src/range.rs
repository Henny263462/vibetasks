use crate::days::{away, monday, shift};
use crate::model::Task;
use jiff::civil::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Range {
    Late,
    Today,
    Tomorrow,
    Week,
    Next,
    Later,
    Open,
}

pub const RANGES: [Range; 7] = [Range::Late, Range::Today, Range::Tomorrow, Range::Week, Range::Next, Range::Later, Range::Open];

impl Range {
    pub fn of(due: Option<Date>, today: Date) -> Self {
        let Some(due) = due else { return Self::Open };
        let next = shift(monday(today), 7);
        match away(today, due) {
            ..0 => Self::Late,
            0 => Self::Today,
            1 => Self::Tomorrow,
            _ if due < next => Self::Week,
            _ if due < shift(next, 7) => Self::Next,
            _ => Self::Later,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Late => "Overdue",
            Self::Today => "Today",
            Self::Tomorrow => "Tomorrow",
            Self::Week => "This week",
            Self::Next => "Next week",
            Self::Later => "Later",
            Self::Open => "No date",
        }
    }
}

pub fn sort(tasks: &mut [Task]) {
    tasks.sort_by_key(|task| (task.due.is_none(), task.due, task.kind != crate::model::Kind::Exam, task.made, task.id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn sorts_days_into_ranges() {
        let today = date(2026, 12, 30);
        let of = |day: i32| Range::of(Some(shift(today, day)), today);
        assert_eq!([-1, 0, 1, 2, 4, 5, 11, 12].map(of), {
            use Range::*;
            [Late, Today, Tomorrow, Week, Week, Next, Next, Later]
        });
        assert_eq!(Range::of(None, today), Range::Open);
        assert!(RANGES.iter().all(|range| vibetasks_lang::known(range.name())));
    }
}
