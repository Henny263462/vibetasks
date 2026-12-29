use super::dates::dates;
use super::widgets::{block, choice, choices, dot, link, pill, small_icon, tip};
use crate::data::{Data, data};
use crate::days::{exact, today, told};
use crate::theme::{Colors, colors, hue};
use gpui::{Context, Div, Entity, EventEmitter, Focusable, FontWeight, Subscription, Task as Work, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use std::rc::Rc;
use std::time::Duration;
use vibetasks_core::Date;
use vibetasks_core::days::shift;
use vibetasks_core::model::{Kind, Task};
use vibetasks_lang::{t, tf};
use vibetasks_store::book::Change;

const PAUSE: Duration = Duration::from_millis(500);

pub struct Detail {
    task: Task,
    title: Entity<InputState>,
    note: Entity<TextareaState>,
    first: Option<Date>,
    storing: Option<Work<()>>,
    _watch: [Subscription; 4],
}

pub struct Close;

impl EventEmitter<Close> for Detail {}

impl Detail {
    pub fn new(task: Task, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(t("What is to do?")).default_value(task.title.clone()));
        let note = cx.new(|cx| TextareaState::new(window, cx).placeholder(t("Notes")).default_value(task.note.clone()));
        let watch = [
            cx.subscribe(&title, |detail, _, event: &InputEvent, cx| detail.typed(event, cx)),
            cx.subscribe(&note, |detail, _, event: &InputEvent, cx| detail.typed(event, cx)),
            cx.observe_in(&data(cx), window, Self::follow),
            cx.on_app_quit(|detail, cx| {
                detail.flush(cx);
                async {}
            }),
        ];
        Self { task, title, note, first: None, storing: None, _watch: watch }
    }

    pub fn has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.title.focus_handle(cx).contains_focused(window, cx) || self.note.focus_handle(cx).contains_focused(window, cx)
    }

    pub fn id(&self) -> u64 {
        self.task.id
    }

    fn follow(&mut self, data: Entity<Data>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = data.read(cx).book.task(self.task.id).cloned() else {
            self.storing = None;
            return cx.emit(Close);
        };
        if self.storing.is_none() {
            if task.title != self.task.title {
                self.title.update(cx, |title, cx| title.set_value(task.title.clone(), window, cx));
            }
            if task.note != self.task.note {
                self.note.update(cx, |note, cx| note.set_value(task.note.clone(), window, cx));
            }
            self.task = task;
        }
        cx.notify();
    }

    fn typed(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                self.storing = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(PAUSE).await;
                    let _ = this.update(cx, |detail, cx| detail.flush(cx));
                }));
            }
            InputEvent::Blur | InputEvent::PressEnter { .. } => self.flush(cx),
            _ => {}
        }
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) {
        if self.storing.take().is_none() {
            return;
        }
        let (title, note) = (self.title.read(cx).value().trim().to_string(), self.note.read(cx).value().trim_end().to_string());
        let Some(now) = data(cx).read(cx).book.task(self.task.id).cloned() else { return };
        let title = if title.is_empty() { now.title.clone() } else { title };
        if (&title, &note) != (&now.title, &now.note) {
            self.change(Task { title, note, ..now }, cx);
        }
    }

    fn change(&mut self, task: Task, cx: &mut Context<Self>) {
        self.task = task.clone();
        data(cx).update(cx, |data, cx| drop(data.make(vec![Change::Task(task)], cx)));
        cx.notify();
    }

    fn set(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Task)) {
        self.flush(cx);
        let mut task = self.task.clone();
        change(&mut task);
        self.change(task, cx);
    }

    fn day(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (due, today) = (self.task.due, today());
        let next = data(cx).read(cx).next(self.task.subject);
        let quick = [("due-today", t("Today").to_string(), Some(today)), ("due-next", t("Tomorrow").into(), Some(shift(today, 1)))];
        let lesson = next.map(|next| ("due-lesson", tf("Next lesson, {}", &[&exact(next)]), Some(next)));
        let pills = quick.into_iter().chain(lesson).chain([("due-none", t("No date").into(), None)]).map(|(id, name, day)| {
            pill(id, name, due == day, c).on_click(cx.listener(move |detail, _, _, cx| {
                detail.first = None;
                detail.set(cx, |task| task.due = day);
            }))
        });
        let pills: Vec<_> = pills.collect();
        let detail = cx.weak_entity();
        let choose = Rc::new(move |day: Date, done: bool, _: &mut Window, cx: &mut gpui::App| {
            let _ = detail.update(cx, |detail, cx| {
                detail.first = Some(day.first_of_month());
                if done {
                    detail.set(cx, |task| task.due = Some(day));
                }
                cx.notify();
            });
        });
        let first = self.first.or(due).unwrap_or(today).first_of_month();
        let shown = due.map(told);
        block(t("Due"), c)
            .child(div().pb(px(9.)).font_weight(FontWeight::MEDIUM).child(shown.unwrap_or_else(|| t("No date").into())))
            .child(div().flex().flex_wrap().gap(px(5.)).pb(px(11.)).children(pills))
            .child(div().p(px(7.)).rounded(px(10.)).border_1().border_color(c.line).child(dates(first, due, c, choose)))
    }

    fn subjects(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let subjects = data(cx).read(cx).book.subjects.clone();
        let own = subjects.into_iter().map(|subject| (Some(subject.id), subject.name, hue(&subject.color, c)));
        let all = own.chain([(None, t("No subject").to_string(), c.low.into())]).map(|(id, name, color)| {
            let key = id.map_or(0, |id| id as usize);
            let label = pill(("subject", key), "", self.task.subject == id, c).child(dot(8., color)).child(name);
            label.on_click(cx.listener(move |detail, _, _, cx| detail.set(cx, |task| task.subject = id)))
        });
        block(t("Subject"), c).child(div().flex().flex_wrap().gap(px(5.)).children(all.collect::<Vec<_>>()))
    }
}

impl Render for Detail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let (id, done) = (self.task.id, self.task.done.is_some());
        let kinds = [(t("Homework"), Kind::Task), (t("Exam"), Kind::Exam)].map(|(name, kind)| {
            choice(name, self.task.kind == kind, &c).on_click(cx.listener(move |detail, _, _, cx| detail.set(cx, |task| task.kind = kind)))
        });
        let head = div()
            .h(px(50.))
            .pl(px(18.))
            .pr(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .child(choices(&c).children(kinds))
            .child(div().flex_1())
            .child(small_icon("detail-trash", "trash", &c).tooltip(tip(t("Delete"), "")).on_click(cx.listener(move |detail, _, _, cx| {
                detail.flush(cx);
                data(cx).update(cx, |data, cx| data.tell(t("Deleted"), vec![Change::NoTask(id)], cx));
            })))
            .child(small_icon("detail-x", "x", &c).tooltip(tip(t("Close"), "Esc")).on_click(cx.listener(|_, _, _, cx| cx.emit(Close))));
        let title = div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD);
        let title = title.child(Input::new(&self.title).appearance(false).bordered(false).focus_bordered(false).text_size(px(17.)));
        let note = div().h(px(120.)).flex_none().p(px(3.)).rounded(px(10.)).border_1().border_color(c.line).text_size(px(13.5));
        let note = note.child(Textarea::new(&self.note).appearance(false).bordered(false).h(gpui::relative(1.)));
        let foot = link("detail-done", if done { t("Not done yet") } else { t("Mark as done") }, &c)
            .on_click(cx.listener(move |detail, _, _, cx| {
                detail.flush(cx);
                data(cx).update(cx, |data, cx| data.flip(id, cx));
            }))
            .text_color(c.accent);
        let body = div()
            .id("detail")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(18.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(17.))
            .child(div().flex_none().ml(px(-10.)).mb(px(-6.)).child(title))
            .child(note)
            .child(self.day(&c, cx).flex_none())
            .child(self.subjects(&c, cx).flex_none())
            .child(div().flex().child(foot));
        div().w(px(340.)).h_full().flex_none().flex().flex_col().border_l_1().border_color(c.line).child(head).child(body)
    }
}
