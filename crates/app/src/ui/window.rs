use super::covers::{Menu, Question, Toast};
use super::desk::Desk;
use super::detail::{Close, Detail};
use super::enlist::Enlist;
use super::lesson::LessonEdit;
use super::quick::{Added, Quick};
use super::share::Share;
use super::subject::SubjectEdit;
use crate::data::{Told, data};
use crate::days::today;
use crate::link::link;
use crate::renew::renew;
use crate::shelf::shelf;
use crate::theme::{self, FONT, colors};
use gpui::{Context, Entity, FocusHandle, Focusable, KeyDownEvent, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::days::monday;
use vibetasks_core::{Date, Id};
use vibetasks_lang::t;
use vibetasks_store::Undo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Tasks,
    Calendar,
    Table,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Only {
    Subject(Id),
    List(Id),
}

pub(super) enum Editor {
    Subject(SubjectEdit),
    Lesson(LessonEdit),
    Share(Entity<Share>),
    Enlist(Entity<Enlist>),
}

pub struct Main {
    pub(super) focus: FocusHandle,
    pub(super) search: Entity<InputState>,
    pub(super) quick: Entity<Quick>,
    pub(super) view: View,
    pub(super) only: Option<Only>,
    pub(super) exams: bool,
    pub(super) month: Date,
    pub(super) day: Date,
    pub(super) week: Date,
    pub(super) detail: Option<Entity<Detail>>,
    pub(super) menu: Option<Menu>,
    pub(super) question: Option<Question>,
    pub(super) editor: Option<Editor>,
    pub(super) desk: Option<Desk>,
    pub(super) toast: Option<Toast>,
    pub(super) undo: Option<Undo>,
    today: Date,
    closing: Option<Subscription>,
    _watch: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search")));
        let quick = cx.new(|cx| Quick::new(window, cx));
        let watch = vec![
            cx.observe(&shelf(cx), |_, _, cx| cx.notify()),
            cx.observe(&data(cx), |main, _, cx| main.follow(cx)),
            cx.observe(&link(cx), |_, _, cx| cx.notify()),
            cx.subscribe(&data(cx), |main, _, told: &Told, cx| match told {
                Told::Note(text) => main.say(text.clone(), false, cx),
                Told::Bad(text) => main.say(text.clone(), true, cx),
                Told::Done(text, back) => {
                    main.undo = Some(back.clone());
                    main.say(text.clone(), false, cx);
                }
            }),
            cx.subscribe_in(&search, window, |main, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) && main.view != View::Tasks && !main.search.read(cx).value().is_empty() {
                    main.go(View::Tasks, window, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&quick, |main, _, _: &Added, cx| {
                main.undo = None;
                cx.notify();
            }),
            cx.subscribe(&renew(cx), |_, _, _: &crate::renew::Ready, cx| cx.notify()),
            cx.observe_window_appearance(window, |_, window, cx| theme::apply(window, cx)),
        ];
        let today = today();
        let mut main = Self {
            focus: cx.focus_handle(),
            search,
            quick,
            view: View::Tasks,
            only: None,
            exams: false,
            month: today.first_of_month(),
            day: today,
            week: monday(today),
            detail: None,
            menu: None,
            question: None,
            editor: None,
            desk: None,
            toast: None,
            undo: None,
            today,
            closing: None,
            _watch: watch,
        };
        window.focus(&main.quick.read(cx).input.focus_handle(cx), cx);
        if let Some(trouble) = data(cx).update(cx, |data, _| data.trouble.take()) {
            main.say(trouble, true, cx);
        }
        main
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let today = today();
        if today != self.today {
            if self.day == self.today {
                (self.day, self.month) = (today, today.first_of_month());
            }
            if self.week == monday(self.today) {
                self.week = monday(today);
            }
            self.today = today;
        }
        let book = &data(cx).read(cx).book;
        let is_gone = self.only.is_some_and(|only| match only {
            Only::Subject(id) => book.subject(id).is_none(),
            Only::List(id) => book.list(id).is_none(),
        });
        if is_gone {
            self.only = None;
        }
        cx.notify();
    }

    pub(super) fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.pick(None, window, cx);
        if view != View::Tasks {
            self.search.update(cx, |search, cx| search.set_value("", window, cx));
        }
        (self.view, self.only) = (view, None);
        cx.notify();
    }

    pub fn pick(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let quick = self.quick.read(cx).input.focus_handle(cx).contains_focused(window, cx);
        let held = quick || self.detail.as_ref().is_some_and(|detail| detail.read(cx).has_focus(window, cx));
        if let Some(old) = self.detail.take() {
            old.update(cx, |detail, cx| detail.flush(cx));
        }
        if held {
            window.focus(&self.focus, cx);
        }
        let task = id.and_then(|id| data(cx).read(cx).book.task(id).cloned());
        let detail = task.map(|task| cx.new(|cx| Detail::new(task, window, cx)));
        self.closing = detail.as_ref().map(|detail| cx.subscribe_in(detail, window, |main, _, _: &Close, window, cx| main.pick(None, window, cx)));
        self.detail = detail;
        cx.notify();
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) {
        if let Some(detail) = &self.detail {
            detail.update(cx, |detail, cx| detail.flush(cx));
        }
    }

    pub(super) fn shut_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        self.toast = None;
        if let Some(back) = self.undo.take() {
            data(cx).update(cx, |data, cx| data.back(back, cx));
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        let control = held.control && !held.alt;
        match key {
            "enter" if self.question.is_some() => self.agree(window, cx),
            "escape" if self.menu.is_some() => self.menu = None,
            "escape" if self.question.is_some() => self.question = None,
            "escape" if self.editor.is_some() => self.shut_editor(window, cx),
            "escape" if self.detail.is_some() => self.pick(None, window, cx),
            "escape" if !self.search.read(cx).value().is_empty() => {
                self.search.update(cx, |search, cx| search.set_value("", window, cx));
                window.focus(&self.focus, cx);
            }
            _ if self.question.is_some() || self.editor.is_some() => return,
            "f" if control => {
                shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side = true));
                window.focus(&self.search.focus_handle(cx), cx);
            }
            "n" if control => {
                if !matches!(self.view, View::Tasks | View::Calendar) {
                    self.go(View::Tasks, window, cx);
                }
                if self.view == View::Calendar {
                    self.pick(None, window, cx);
                }
                window.focus(&self.quick.read(cx).input.focus_handle(cx), cx);
            }
            "z" if control && self.undo.is_some() => self.back(cx),
            "b" if control => shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side ^= true)),
            "," if control => self.settings(0, window, cx),
            digit if control => {
                let place = digit.parse::<usize>().ok().and_then(|digit| super::side::PLACES.get(digit.checked_sub(1)?));
                let Some((view, ..)) = place else { return };
                self.go(*view, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let saved = &shelf(cx).read(cx).saved;
        let (side, wide) = (saved.side, saved.side_width);
        let day = (self.view == View::Calendar).then_some(self.day);
        let only = self.only;
        self.quick.update(cx, |quick, cx| quick.aim(day, only, cx));
        let content = match self.view {
            View::Tasks => self.tasks(&c, cx),
            View::Calendar => self.calendar(&c, cx),
            View::Table => self.table(window, &c, cx),
            View::Done => self.done(&c, cx),
        };
        let middle = div().flex_1().min_w_0().h_full().flex().overflow_hidden().bg(c.panel).rounded(px(10.)).border_1().border_color(c.line);
        let middle = middle.child(div().flex_1().min_w_0().h_full().child(content)).children(self.detail.clone());
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .pb(px(8.))
            .pr(px(8.))
            .when(!side, |body| body.pl(px(8.)))
            .when(side, |body| body.child(div().w(px(wide)).h_full().flex_none().child(self.side(&c, cx))).child(self.grip(cx)))
            .child(middle);
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.header(window, cx))
            .child(body)
            .children(self.covers(&c, cx))
    }
}
