use super::quick::Added;
use crate::data::data;
use crate::days::{exact, today};
use crate::theme::{Colors, colors, hue};
use gpui::{Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla, KeyDownEvent, Subscription, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use vibetasks_core::days::shift;
use vibetasks_core::model::Kind;
use vibetasks_core::quick::{Found, Pick, Wish};
use vibetasks_core::words::When;
use vibetasks_core::{Date, Id};
use vibetasks_lang::{t, tf};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stop {
    Title,
    Subject,
    Due,
    Day,
    Kind,
    List,
    Note,
    Save,
}

const ROWS: [Stop; 6] = [Stop::Subject, Stop::Due, Stop::Day, Stop::Kind, Stop::List, Stop::Save];
pub(super) const KINDS: [(&str, Kind); 2] = [("Homework", Kind::Task), ("Exam", Kind::Exam)];

pub struct Form {
    pub(super) title: Entity<InputState>,
    pub(super) note: Entity<TextareaState>,
    wish: Wish,
    other: bool,
    pub(super) list: Option<Id>,
    rows: [FocusHandle; 6],
    _watch: [Subscription; 3],
}

impl EventEmitter<Added> for Form {}

impl Form {
    pub fn new(text: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(t("What is to do?")).default_value(text.clone()));
        title.update(cx, |title, cx| title.set_selections(vec![(text.len()..text.len(), false)], cx));
        let note = cx.new(|cx| TextareaState::new(window, cx).placeholder(t("Notes")).submit_on_enter(true));
        let watch = [
            cx.subscribe_in(&title, window, |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { shift: true, .. } => form.go(Stop::Note, window, cx),
                InputEvent::PressEnter { .. } => form.save(window, cx),
                _ => cx.notify(),
            }),
            cx.subscribe_in(&note, window, |form, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    form.save(window, cx);
                }
            }),
            cx.observe(&data(cx), |_, _, cx| cx.notify()),
        ];
        Self {
            title,
            note,
            wish: Wish::default(),
            other: false,
            list: None,
            rows: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            _watch: watch,
        }
    }

    pub(super) fn handle(&self, stop: Stop, cx: &Context<Self>) -> FocusHandle {
        match stop {
            Stop::Title => self.title.focus_handle(cx),
            Stop::Note => self.note.focus_handle(cx),
            _ => self.rows[ROWS.iter().position(|row| *row == stop).unwrap_or(0)].clone(),
        }
    }

    pub(super) fn go(&self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.handle(stop, cx), cx);
        cx.notify();
    }

    fn here(&self, window: &Window, cx: &Context<Self>) -> Stop {
        let rows = ROWS.into_iter().chain([Stop::Note]);
        rows.into_iter().find(|stop| self.handle(*stop, cx).is_focused(window)).unwrap_or(Stop::Title)
    }

    pub(super) fn found(&self, cx: &Context<Self>) -> Found {
        data(cx).read(cx).read(self.title.read(cx).value().trim(), self.wish)
    }

    pub(super) fn subjects(&self, found: &Found, c: &Colors, cx: &Context<Self>) -> Vec<(Option<Pick>, String, Hsla)> {
        let book = &data(cx).read(cx).book;
        let own = book.subjects.iter().map(|subject| (Some(Pick::Own(subject.id)), subject.name.clone(), hue(&subject.color, c)));
        let new = found.subject.and_then(|pick| match pick {
            Pick::New(known) => Some((Some(pick), tf("{} (new)", &[&t(known.name)]), hue(known.color, c))),
            Pick::Own(_) => None,
        });
        own.chain(new).chain([(None, t("No subject").into(), c.low.into())]).collect()
    }

    pub(super) fn dues(&self, found: &Found, cx: &Context<Self>) -> (Vec<(String, Option<When>)>, usize) {
        let today = today();
        let lesson = match found.subject {
            Some(Pick::Own(id)) => data(cx).read(cx).next(Some(id)),
            _ => None,
        };
        let day = |name, by| (t(name).to_string(), Some(When::Day(shift(today, by))));
        let mut dues: Vec<_> = lesson.map(|date| (tf("Next lesson, {}", &[&exact(date)]), Some(When::Lesson))).into_iter().collect();
        dues.extend([day("Today", 0), day("Tomorrow", 1), day("In a week", 7)]);
        dues.extend([(t("No date").to_string(), Some(When::Never)), (t("Other date").to_string(), None)]);
        let last = dues.len() - 1;
        let place = |when: When| dues.iter().position(|(_, own)| *own == Some(when));
        let at = match (found.due, self.wish.when) {
            _ if self.other => Some(last),
            (None, _) => place(When::Never),
            (_, Some(When::Lesson)) => place(When::Lesson),
            _ if found.guessed => place(When::Lesson),
            (Some(due), _) => place(When::Day(due)).or(place(When::Lesson).filter(|_| lesson == Some(due))),
        };
        (dues, at.unwrap_or(last))
    }

    pub(super) fn set_subject(&mut self, pick: Option<Pick>, cx: &mut Context<Self>) {
        self.wish.subject = Some(pick);
        cx.notify();
    }

    pub(super) fn set_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.wish.kind = Some(kind);
        cx.notify();
    }

    pub(super) fn set_due(&mut self, when: Option<When>, cx: &mut Context<Self>) {
        match when {
            Some(when) => (self.wish.when, self.other) = (Some(when), false),
            None => self.set_day(self.found(cx).due.unwrap_or(shift(today(), 1)), cx),
        }
        cx.notify();
    }

    pub(super) fn set_day(&mut self, day: Date, cx: &mut Context<Self>) {
        (self.wish.when, self.other) = (Some(When::Day(day)), true);
        cx.notify();
    }

    pub(super) fn lists(&self, cx: &Context<Self>) -> Vec<(Option<Id>, String)> {
        let lists = data(cx).read(cx).book.lists.iter().filter(|list| !list.gone && list.may_edit());
        [(None, t("Only for me").to_string())].into_iter().chain(lists.map(|list| (Some(list.id), list.name.clone()))).collect()
    }

    fn turn(&mut self, stop: Stop, by: isize, cx: &mut Context<Self>) {
        let found = self.found(cx);
        let next = |at: usize, count: usize| (at as isize + by).rem_euclid(count as isize) as usize;
        match stop {
            Stop::Title | Stop::Subject => {
                let all = self.subjects(&found, &colors(cx), cx);
                let at = all.iter().position(|(pick, ..)| *pick == found.subject).unwrap_or(all.len() - 1);
                self.set_subject(all[next(at, all.len())].0, cx);
            }
            Stop::Due => {
                let (dues, at) = self.dues(&found, cx);
                self.set_due(dues[next(at, dues.len())].1, cx);
            }
            Stop::Day => self.set_day(shift(found.due.unwrap_or(today()), by as i32), cx),
            Stop::Kind => self.set_kind(if found.kind == Kind::Task { Kind::Exam } else { Kind::Task }, cx),
            Stop::List => {
                let lists = self.lists(cx);
                let at = lists.iter().position(|(id, _)| *id == self.list).unwrap_or(0);
                self.list = lists[next(at, lists.len())].0;
                cx.notify();
            }
            Stop::Note | Stop::Save => {}
        }
    }

    pub(super) fn subject_by(&mut self, by: isize, window: &Window, cx: &mut Context<Self>) {
        if self.here(window, cx) == Stop::Title {
            self.turn(Stop::Title, by, cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stop = self.here(window, cx);
        if matches!(stop, Stop::Title | Stop::Note) || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
            return;
        }
        let far = if stop == Stop::Day { 7 } else { 1 };
        match event.keystroke.key.as_str() {
            "enter" => self.save(window, cx),
            "space" if stop == Stop::Save => self.save(window, cx),
            "left" => self.turn(stop, -1, cx),
            "right" => self.turn(stop, 1, cx),
            "up" => self.turn(stop, -far, cx),
            "down" => self.turn(stop, far, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.title.read(cx).value().trim().is_empty() {
            return self.go(Stop::Title, window, cx);
        }
        let (found, note, list) = (self.found(cx), self.note.read(cx).value().trim_end().to_string(), self.list);
        if data(cx).update(cx, |data, cx| data.add(found, note, list, cx)) {
            cx.emit(Added);
        }
    }
}
