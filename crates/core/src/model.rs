use crate::id::Id;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Task,
    Exam,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: Id,
    pub title: String,
    pub note: String,
    pub subject: Option<Id>,
    pub kind: Kind,
    pub due: Option<Date>,
    pub made: Option<DateTime>,
    pub done: Option<DateTime>,
    pub list: Option<Id>,
    pub label: String,
    pub paint: String,
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subject {
    pub id: Id,
    pub name: String,
    pub color: String,
    #[serde(skip)]
    pub guest: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Viewer,
    Editor,
    Owner,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub id: Id,
    pub name: String,
    pub owner: String,
    pub role: Role,
    pub gone: bool,
}

impl List {
    pub fn may_edit(&self) -> bool {
        self.gone || self.role >= Role::Editor
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Week {
    #[default]
    Every,
    A,
    B,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    pub id: Id,
    pub subject: Id,
    pub day: u8,
    pub hour: u8,
    pub long: u8,
    pub room: String,
    pub teacher: String,
    pub week: Week,
}

impl Lesson {
    pub fn last(&self) -> u8 {
        self.hour + self.long.max(1) - 1
    }

    pub fn covers(&self, hour: u8) -> bool {
        (self.hour..=self.last()).contains(&hour)
    }

    pub fn meets(&self, other: &Self) -> bool {
        let weeks = self.week == Week::Every || other.week == Week::Every || self.week == other.week;
        weeks && self.day == other.day && self.hour <= other.last() && other.hour <= self.last()
    }
}

impl Task {
    pub fn fits(&self, seek: &str, subject: &str) -> bool {
        let text = format!("{} {} {subject}", self.title, self.note).to_lowercase();
        seek.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lessons_meet_only_in_the_same_week() {
        let one = Lesson { day: 1, hour: 2, long: 2, ..Lesson::default() };
        let two = Lesson { day: 1, hour: 3, long: 1, ..Lesson::default() };
        assert!(one.meets(&two) && one.covers(3) && !one.covers(4));
        assert!(!one.meets(&Lesson { hour: 4, ..two.clone() }));
        let (a, b) = (Lesson { week: Week::A, ..one }, Lesson { week: Week::B, ..two });
        assert!(!a.meets(&b));
    }

    #[test]
    fn searches_every_word() {
        let task = Task { title: "Seite 42".into(), note: "nur gerade Nummern".into(), ..Task::default() };
        assert!(task.fits("mathe 42", "Mathe") && task.fits("NUMMERN", "") && !task.fits("43", "Mathe"));
    }
}
