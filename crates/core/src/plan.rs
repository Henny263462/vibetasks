use crate::days::{away, monday, shift, weekday};
use crate::hours::Hour;
use crate::id::Id;
use crate::model::{Lesson, Week};
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

const AHEAD: i32 = 28;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub hours: Vec<Hour>,
    pub weekend: bool,
    pub first_a: Option<Date>,
}

impl Default for Frame {
    fn default() -> Self {
        Self { hours: crate::hours::usual(), weekend: false, first_a: None }
    }
}

impl Frame {
    pub fn week(&self, date: Date) -> Week {
        match self.first_a {
            None => Week::Every,
            Some(first) => {
                let weeks = away(monday(first), monday(date)).div_euclid(7);
                if weeks.rem_euclid(2) == 0 { Week::A } else { Week::B }
            }
        }
    }

    pub fn turn(&mut self, today: Date, week: Week) {
        self.first_a = match week {
            Week::Every => None,
            Week::A => Some(monday(today)),
            Week::B => Some(shift(monday(today), 7)),
        };
    }

    pub fn holds(&self, lesson: &Lesson, date: Date) -> bool {
        let week = self.week(date);
        lesson.day == weekday(date) && (lesson.week == Week::Every || week == Week::Every || lesson.week == week)
    }

    pub fn span(&self, lesson: &Lesson) -> Option<Hour> {
        let start = self.hours.get(lesson.hour as usize)?.start;
        let end = self.hours.get(lesson.last() as usize).or(self.hours.last())?.end;
        Some(Hour { start, end })
    }

    pub fn day<'a>(&self, lessons: &'a [Lesson], date: Date) -> Vec<&'a Lesson> {
        let mut here: Vec<_> = lessons.iter().filter(|lesson| self.holds(lesson, date)).collect();
        here.sort_by_key(|lesson| lesson.hour);
        here
    }

    pub fn next_of(&self, lessons: &[Lesson], subject: Id, today: Date) -> Option<Date> {
        let own: Vec<_> = lessons.iter().filter(|lesson| lesson.subject == subject).collect();
        (1..=AHEAD).map(|day| shift(today, day)).find(|date| own.iter().any(|lesson| self.holds(lesson, *date)))
    }

    pub fn coming<'a>(&self, lessons: &'a [Lesson], now: DateTime) -> Option<(&'a Lesson, Date, Hour)> {
        let minute = now.hour() as u16 * 60 + now.minute() as u16;
        (0..=AHEAD).map(|day| shift(now.date(), day)).find_map(|date| {
            let here = self.day(lessons, date).into_iter().filter_map(|lesson| Some((lesson, date, self.span(lesson)?)));
            here.into_iter().find(|(_, date, span)| *date > now.date() || span.end > minute)
        })
    }

    pub fn now_first(&self, lessons: &[Lesson], now: DateTime) -> Vec<Id> {
        let minute = now.hour() as u16 * 60 + now.minute() as u16;
        let here = self.day(lessons, now.date());
        let at = here.iter().rposition(|lesson| self.span(lesson).is_some_and(|span| span.start <= minute)).unwrap_or(0);
        let mut all = Vec::new();
        for lesson in here[at..].iter().chain(&here[..at]) {
            if !all.contains(&lesson.subject) {
                all.push(lesson.subject);
            }
        }
        all
    }

    pub fn running(&self, lessons: &[Lesson], now: DateTime) -> Option<Id> {
        let (lesson, date, span) = self.coming(lessons, now)?;
        let minute = now.hour() as u16 * 60 + now.minute() as u16;
        (date == now.date() && span.start <= minute).then_some(lesson.subject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn lessons() -> Vec<Lesson> {
        let lesson = |id, subject, day, hour, week| Lesson { id: Id(id), subject: Id(subject), day, hour, long: 1, week, ..Lesson::default() };
        vec![lesson(1, 7, 0, 0, Week::Every), lesson(2, 7, 2, 1, Week::A), lesson(3, 8, 2, 0, Week::Every)]
    }

    #[test]
    fn finds_the_next_lesson_of_a_subject() {
        let mut frame = Frame::default();
        let wednesday = date(2026, 12, 30);
        assert_eq!(frame.next_of(&lessons(), Id(7), wednesday), Some(date(2027, 1, 4)));
        assert_eq!(frame.next_of(&lessons(), Id(7), date(2027, 1, 4)), Some(date(2027, 1, 6)));
        frame.turn(wednesday, Week::A);
        assert_eq!(frame.next_of(&lessons(), Id(7), date(2027, 1, 4)), Some(date(2027, 1, 11)));
        assert_eq!(frame.next_of(&lessons(), Id(9), wednesday), None);
    }

    #[test]
    fn weeks_take_turns_in_both_directions() {
        let mut frame = Frame::default();
        let today = date(2026, 12, 30);
        assert_eq!(frame.week(today), Week::Every);
        frame.turn(today, Week::B);
        assert_eq!([-14, -7, 0, 7, 14].map(|day| frame.week(shift(today, day))), [Week::B, Week::A, Week::B, Week::A, Week::B]);
    }

    #[test]
    fn the_lesson_that_runs_or_just_ended_comes_first() {
        let (frame, all) = (Frame::default(), lessons());
        let first = |hour, minute| frame.now_first(&all, date(2026, 12, 30).at(hour, minute, 0, 0));
        assert_eq!(first(7, 0), [Id(8), Id(7)]);
        assert_eq!(first(8, 47), [Id(8), Id(7)]);
        assert_eq!(first(9, 0), [Id(7), Id(8)]);
        assert_eq!(first(20, 0), [Id(7), Id(8)]);
        assert!(frame.now_first(&all, date(2027, 1, 2).at(9, 0, 0, 0)).is_empty());
    }

    #[test]
    fn knows_what_comes_next() {
        let (frame, all) = (Frame::default(), lessons());
        let coming = |hour, minute| frame.coming(&all, date(2026, 12, 30).at(hour, minute, 0, 0)).map(|(lesson, date, _)| (lesson.id.0, date.day()));
        assert_eq!(coming(7, 0), Some((3, 30)));
        assert_eq!(coming(8, 45), Some((2, 30)));
        assert_eq!(coming(20, 0), Some((1, 4)));
        assert_eq!(frame.running(&all, date(2026, 12, 30).at(8, 10, 0, 0)), Some(Id(8)));
        assert_eq!(frame.running(&all, date(2026, 12, 30).at(8, 47, 0, 0)), None);
    }
}
