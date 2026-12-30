use crate::book::Book;
use anyhow::Result;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use vibetasks_core::Id;
use vibetasks_core::hours::Hour;
use vibetasks_core::model::{Kind, Lesson, Subject, Task, Week};
use vibetasks_core::plan::Frame;
use vibetasks_core::subjects;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct User {
    active_timetable_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Period {
    start_min: u16,
    end_min: u16,
}

#[derive(Deserialize)]
struct Table {
    id: String,
    #[serde(default)]
    periods: Vec<Period>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    #[serde(default)]
    timetable_id: String,
    subject: String,
    weekday: u8,
    start_min: u16,
    end_min: u16,
    room: Option<String>,
    teacher: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Entry {
    title: String,
    details: Option<String>,
    subject: Option<String>,
    due_at: Option<String>,
    starts_at: Option<String>,
    created_at: Option<String>,
    done: bool,
    done_at: Option<String>,
    kind: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Cache {
    user: User,
    timetables: Vec<Table>,
    lessons: Vec<Row>,
    tasks: Vec<Entry>,
    events: Vec<Entry>,
}

pub fn old_place(local: &Path) -> Option<PathBuf> {
    Some(local.join("Hausi").join("cache.json")).filter(|path| path.is_file())
}

fn moment(text: &Option<String>) -> Option<DateTime> {
    let text = text.as_deref()?;
    let here = text.parse::<Timestamp>().ok().map(|stamp| stamp.to_zoned_datetime(TimeZone::system()).datetime());
    here.or_else(|| text.parse().ok())
}

fn subject(book: &mut Book, name: &str) -> Option<Id> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if let Some(known) = book.subjects.iter().find(|known| known.name.eq_ignore_ascii_case(name)) {
        return Some(known.id);
    }
    let id = Id(book.subjects.len() as u128 + 1);
    book.subjects.push(Subject { id, name: name.into(), color: subjects::color(name, book.subjects.len()).into(), guest: false });
    Some(id)
}

fn frame(periods: &[Period], rows: &[&Row]) -> Frame {
    let mut hours: Vec<Hour> = periods.iter().map(|period| Hour { start: period.start_min, end: period.end_min }).collect();
    if hours.is_empty() {
        hours = rows.iter().map(|row| Hour { start: row.start_min, end: row.end_min }).collect();
    }
    hours.sort_by_key(|hour| (hour.start, hour.end));
    hours.dedup_by_key(|hour| hour.start);
    let weekend = rows.iter().any(|row| row.weekday > 4);
    if hours.is_empty() { Frame::default() } else { Frame { hours, weekend, first_a: None } }
}

fn place(hours: &[Hour], row: &Row) -> (u8, u8) {
    let near = |at: u16, of: fn(&Hour) -> u16| {
        let best = hours.iter().enumerate().min_by_key(|(_, hour)| of(hour).abs_diff(at));
        best.map_or(0, |(index, _)| index as u8)
    };
    let (first, last) = (near(row.start_min, |hour| hour.start), near(row.end_min, |hour| hour.end));
    (first, last.saturating_sub(first) + 1)
}

pub fn old(path: &Path) -> Result<Book> {
    let text = std::fs::read_to_string(path)?;
    let cache: Cache = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let mut book = Book::default();
    let active = cache.user.active_timetable_id.or_else(|| cache.timetables.first().map(|table| table.id.clone())).unwrap_or_default();
    let rows: Vec<&Row> = cache.lessons.iter().filter(|row| row.weekday < 7 && (active.is_empty() || row.timetable_id == active)).collect();
    let periods = cache.timetables.iter().find(|table| table.id == active).map_or(&[][..], |table| &table.periods);
    book.frame = frame(periods, &rows);
    for row in rows {
        let Some(subject) = subject(&mut book, &row.subject) else { continue };
        let (hour, long) = place(&book.frame.hours, row);
        let (room, teacher) = (row.room.clone().unwrap_or_default(), row.teacher.clone().unwrap_or_default());
        let id = Id(book.lessons.len() as u128 + 1);
        book.lessons.push(Lesson { id, subject, day: row.weekday, hour, long, room, teacher, week: Week::Every });
    }
    for entry in cache.tasks.into_iter().chain(cache.events) {
        let exam = entry.kind.as_deref().is_some_and(|kind| kind != "other");
        let done = entry.done.then(|| moment(&entry.done_at).or_else(|| moment(&entry.created_at))).flatten();
        let task = Task {
            id: Id(book.tasks.len() as u128 + 1),
            subject: subject(&mut book, entry.subject.as_deref().unwrap_or_default()),
            kind: if exam { Kind::Exam } else { Kind::Task },
            due: moment(&entry.due_at).or_else(|| moment(&entry.starts_at)).map(|time| time.date()),
            made: moment(&entry.created_at),
            done: if entry.done { done.or(Some(DateTime::constant(2026, 1, 1, 0, 0, 0, 0))) } else { None },
            title: entry.title,
            note: entry.details.unwrap_or_default(),
            ..Task::default()
        };
        book.tasks.push(task);
    }
    Ok(book)
}

#[cfg(test)]
mod tests;
