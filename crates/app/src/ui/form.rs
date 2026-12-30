use super::glide::Glide;
use super::quick::Added;
use super::steps::{Act, Row};
use crate::data::data;
use crate::days::today;
use gpui::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, KeyDownEvent, ScrollHandle, Subscription, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use vibetasks_core::days::shift;
use vibetasks_core::model::Kind;
use vibetasks_core::quick::{Found, Wish};
use vibetasks_core::words::When;
use vibetasks_core::{Date, Id};
use vibetasks_lang::t;
use vibetasks_win::wants_motion;

gpui::actions!(steps, [Forth, Back]);

pub(super) const PLACE: &str = "Steps";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("tab", Forth, Some(PLACE)), KeyBinding::new("shift-tab", Back, Some(PLACE))]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    Title,
    Note,
    Subject,
    Others,
    Due,
    Day,
    List,
}

pub(super) const HIGH: f32 = 32.;
pub(super) const VIEW: f32 = 8. * HIGH;

pub struct Form {
    pub(super) title: Entity<InputState>,
    pub(super) note: Entity<TextareaState>,
    pub(super) wish: Wish,
    pub(super) list: Option<Id>,
    pub(super) day: Date,
    pub(super) step: Step,
    pub(super) rows: Vec<Row>,
    pub(super) at: usize,
    pub(super) mark: Glide,
    pub(super) turn: Glide,
    pub(super) roll: Option<Glide>,
    pub(super) board: FocusHandle,
    pub(super) scroll: ScrollHandle,
    past: Vec<Step>,
    moves: bool,
    _watch: [Subscription; 2],
}

impl EventEmitter<Added> for Form {}

impl Form {
    pub fn new(text: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(t("What is to do?")).default_value(text.clone()));
        title.update(cx, |title, cx| title.set_selections(vec![(text.len()..text.len(), false)], cx));
        let note = cx.new(|cx| TextareaState::new(window, cx).placeholder(t("Notes, optional")).submit_on_enter(true));
        let watch = [
            cx.subscribe_in(&title, window, |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary: true, .. } => form.save(window, cx),
                InputEvent::PressEnter { .. } => form.next(window, cx),
                _ => cx.notify(),
            }),
            cx.subscribe_in(&note, window, |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary: true, .. } => form.save(window, cx),
                InputEvent::PressEnter { shift: false, .. } => form.next(window, cx),
                _ => {}
            }),
        ];
        let mut form = Self {
            title,
            note,
            wish: Wish::default(),
            list: None,
            day: today(),
            step: Step::Title,
            rows: Vec::new(),
            at: 0,
            mark: Glide::at(0.),
            turn: Glide::at(0.),
            roll: None,
            board: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            past: Vec::new(),
            moves: wants_motion(),
            _watch: watch,
        };
        if text.trim().is_empty() {
            form.show(Step::Title, 0., window, cx);
        } else {
            form.past = vec![Step::Title, Step::Note];
            form.show(Step::Subject, 1., window, cx);
        }
        form
    }

    pub(super) fn found(&self, cx: &Context<Self>) -> Found {
        data(cx).read(cx).read(self.title.read(cx).value().trim(), self.wish)
    }

    fn show(&mut self, step: Step, side: f32, window: &mut Window, cx: &mut Context<Self>) {
        (self.step, self.rows, self.at) = (step, self.rows_of(step, cx), 0);
        self.mark = Glide::at(0.);
        self.turn = if self.moves { Glide::between(side, 0.) } else { Glide::at(0.) };
        (self.scroll, self.roll) = (ScrollHandle::new(), None);
        let focus = match step {
            Step::Title => self.title.focus_handle(cx),
            Step::Note => self.note.focus_handle(cx),
            _ => self.board.clone(),
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    fn go(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.past.push(self.step);
        self.show(step, 1., window, cx);
    }

    pub(super) fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.past.clear();
        self.show(Step::Title, -1., window, cx);
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.past.pop() else { return false };
        self.show(step, -1., window, cx);
        true
    }

    pub(super) fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Title if self.title.read(cx).value().trim().is_empty() => {}
            Step::Title => self.go(Step::Note, window, cx),
            Step::Note => self.go(Step::Subject, window, cx),
            Step::Day => self.take(Act::Due(When::Day(self.day)), window, cx),
            _ => {
                if let Some(act) = self.rows.get(self.at).map(|row| row.act) {
                    self.take(act, window, cx);
                }
            }
        }
    }

    pub(super) fn take(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Subject(pick) => {
                self.wish.subject = Some(pick);
                self.go(Step::Due, window, cx);
            }
            Act::Others => self.go(Step::Others, window, cx),
            Act::Day => {
                self.day = self.found(cx).due.unwrap_or(shift(today(), 1));
                self.go(Step::Day, window, cx);
            }
            Act::Due(when) => {
                self.wish.when = Some(when);
                if self.lists(cx).len() > 1 { self.go(Step::List, window, cx) } else { self.save(window, cx) }
            }
            Act::List(id) => {
                self.list = id;
                self.save(window, cx);
            }
        }
    }

    pub(super) fn is_last(&self, cx: &Context<Self>) -> bool {
        let ends = self.step == Step::Day || matches!(self.rows.get(self.at).map(|row| row.act), Some(Act::Due(_)));
        self.step == Step::List || (ends && self.lists(cx).len() < 2)
    }

    pub(super) fn set_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.wish.kind = Some(kind);
        cx.notify();
    }

    pub(super) fn tab(&mut self, by: i32, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Title => self.set_kind(if self.found(cx).kind == Kind::Task { Kind::Exam } else { Kind::Task }, cx),
            Step::Note if by > 0 => self.next(window, cx),
            Step::Note => drop(self.back(window, cx)),
            _ => self.cycle(by, cx),
        }
    }

    fn cycle(&mut self, by: i32, cx: &mut Context<Self>) {
        if self.step == Step::Day {
            self.day = shift(self.day, by);
        } else if !self.rows.is_empty() {
            self.mark_at((self.at as i32 + by).rem_euclid(self.rows.len() as i32) as usize);
        }
        cx.notify();
    }

    fn mark_at(&mut self, at: usize) {
        self.at = at;
        let place = at as f32 * HIGH;
        if self.moves {
            self.mark.go(place)
        } else {
            self.mark = Glide::at(place)
        }
        let hidden = (self.rows.len() as f32 * HIGH - VIEW).max(0.);
        let (from, to) = (-f32::from(self.scroll.offset().y), (place + HIGH / 2. - VIEW / 2.).clamp(0., hidden));
        self.roll = Some(if self.moves { Glide::between(from, to) } else { Glide::at(to) });
    }

    fn jump(&mut self, letter: &str, cx: &mut Context<Self>) {
        let count = self.rows.len();
        let fits = |at: &usize| self.rows[*at].name.to_lowercase().starts_with(letter);
        if let Some(at) = (1..=count).map(|by| (self.at + by) % count).find(fits) {
            self.mark_at(at);
            cx.notify();
        }
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (keys, far) = (&event.keystroke, if self.step == Step::Day { 7 } else { 1 });
        let picks = !matches!(self.step, Step::Title | Step::Note);
        match keys.key.as_str() {
            "escape" if self.back(window, cx) => {}
            _ if !picks || keys.modifiers.alt => return,
            "enter" if keys.modifiers.control => self.save(window, cx),
            "enter" | "space" => self.next(window, cx),
            "left" => self.cycle(-1, cx),
            "right" => self.cycle(1, cx),
            "up" => self.cycle(-far, cx),
            "down" => self.cycle(far, cx),
            letter if letter.chars().count() == 1 && !keys.modifiers.control => self.jump(letter, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.title.read(cx).value().trim().is_empty() {
            return self.home(window, cx);
        }
        let (found, note, list) = (self.found(cx), self.note.read(cx).value().trim_end().to_string(), self.list);
        if data(cx).update(cx, |data, cx| data.add(found, note, list, cx)) {
            cx.emit(Added);
        }
    }
}
