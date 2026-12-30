use super::form::{Form, Step};
use crate::data::data;
use crate::days::{exact, long, now, today};
use crate::theme::{colors, hue};
use gpui::{Context, Hsla};
use vibetasks_core::Id;
use vibetasks_core::days::shift;
use vibetasks_core::hours::clock;
use vibetasks_core::model::Kind;
use vibetasks_core::quick::Pick;
use vibetasks_core::words::When;
use vibetasks_lang::{t, tf};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Act {
    Subject(Option<Pick>),
    Others,
    Due(When),
    Day,
    List(Option<Id>),
}

pub(super) struct Row {
    pub name: String,
    pub hint: String,
    pub color: Option<Hsla>,
    pub act: Act,
}

impl Row {
    fn new(name: impl Into<String>, act: Act) -> Self {
        Self { name: name.into(), hint: String::new(), color: None, act }
    }

    fn hint(self, hint: String) -> Self {
        Self { hint, ..self }
    }
}

fn first(mut rows: Vec<Row>, act: Act) -> Vec<Row> {
    if let Some(at) = rows.iter().position(|row| row.act == act) {
        rows[..=at].rotate_right(1);
    }
    rows
}

impl Form {
    pub(super) fn rows_of(&self, step: Step, cx: &Context<Self>) -> Vec<Row> {
        match step {
            Step::Subject => self.subjects(cx),
            Step::Others => self.others(cx),
            Step::Due => self.dues(cx),
            Step::List => self.lists(cx),
            Step::Title | Step::Note | Step::Day => Vec::new(),
        }
    }

    pub(super) fn subject_row(&self, pick: Option<Pick>, cx: &Context<Self>) -> Option<Row> {
        let (book, c) = (&data(cx).read(cx).book, colors(cx));
        let (name, color) = match pick {
            None => (t("No subject").into(), c.low.into()),
            Some(Pick::New(known)) => (tf("{} (new)", &[&t(known.name)]), hue(known.color, &c)),
            Some(Pick::Own(id)) => book.subject(id).map(|subject| (subject.name.clone(), hue(&subject.color, &c)))?,
        };
        Some(Row { color: Some(color), ..Row::new(name, Act::Subject(pick)) })
    }

    fn subjects(&self, cx: &Context<Self>) -> Vec<Row> {
        let (book, now) = (&data(cx).read(cx).book, now());
        let today = book.frame.now_first(&book.lessons, now);
        let running = book.frame.running(&book.lessons, now);
        let here = book.frame.day(&book.lessons, now.date());
        let hint = |id: Id| match here.iter().find(|lesson| lesson.subject == id) {
            _ if running == Some(id) => t("now").into(),
            Some(lesson) => book.frame.span(lesson).map(|span| clock(span.start)).unwrap_or_default(),
            None => String::new(),
        };
        let own = |id: Id| self.subject_row(Some(Pick::Own(id)), cx).map(|row| row.hint(hint(id)));
        let chosen = self.wish.subject.or(self.found(cx).subject.map(Some));
        let mut rows: Vec<Row> = match today.is_empty() {
            true => book.subjects.iter().filter_map(|subject| own(subject.id)).collect(),
            false => today.iter().filter_map(|id| own(*id)).collect(),
        };
        if book.subjects.len() > rows.len() {
            rows.push(Row { color: Some(gpui::transparent_black()), ..Row::new(t("Other subject"), Act::Others) });
        }
        rows.extend(self.subject_row(None, cx));
        if let Some(pick) = chosen.filter(|pick| rows.iter().all(|row| row.act != Act::Subject(*pick))) {
            rows.extend(self.subject_row(pick, cx));
        }
        match chosen {
            Some(pick) => first(rows, Act::Subject(pick)),
            None if today.is_empty() => first(rows, Act::Subject(None)),
            None => rows,
        }
    }

    fn others(&self, cx: &Context<Self>) -> Vec<Row> {
        let seen: Vec<Act> = self.subjects(cx).into_iter().map(|row| row.act).collect();
        let all = data(cx).read(cx).book.subjects.iter().map(|subject| Some(Pick::Own(subject.id)));
        all.filter(|pick| !seen.contains(&Act::Subject(*pick))).filter_map(|pick| self.subject_row(pick, cx)).collect()
    }

    fn dues(&self, cx: &Context<Self>) -> Vec<Row> {
        let (found, today) = (self.found(cx), today());
        let lesson = match found.subject {
            Some(Pick::Own(id)) => data(cx).read(cx).next(Some(id)),
            _ => None,
        };
        let mut days: Vec<_> = lesson.map(|date| (t("Next lesson"), When::Lesson, date)).into_iter().collect();
        for (name, by) in [("Tomorrow", 1), ("In a week", 7), ("Today", 0)] {
            let date = shift(today, by);
            if days.iter().all(|(_, _, other)| *other != date) {
                days.push((t(name), When::Day(date), date));
            }
        }
        let chosen = match found.due {
            Some(due) => Act::Due(days.iter().find(|(_, _, date)| *date == due).map_or(When::Day(due), |(_, when, _)| *when)),
            None if found.kind == Kind::Exam && self.wish.when.is_none() => Act::Day,
            None => Act::Due(When::Never),
        };
        let mut rows: Vec<Row> = days.into_iter().map(|(name, when, date)| Row::new(name, Act::Due(when)).hint(exact(date))).collect();
        rows.extend([Row::new(t("Other date"), Act::Day), Row::new(t("No date"), Act::Due(When::Never))]);
        if let (Some(due), false) = (found.due, rows.iter().any(|row| row.act == chosen)) {
            rows.push(Row::new(long(due), chosen));
        }
        first(rows, chosen)
    }

    pub(super) fn lists(&self, cx: &Context<Self>) -> Vec<Row> {
        let lists = data(cx).read(cx).book.lists.iter().filter(|list| !list.gone && list.may_edit());
        let lists = lists.map(|list| Row::new(list.name.clone(), Act::List(Some(list.id))));
        first([Row::new(t("Only for me"), Act::List(None))].into_iter().chain(lists).collect(), Act::List(self.list))
    }
}
