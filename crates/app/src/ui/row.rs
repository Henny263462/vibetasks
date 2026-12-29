use super::widgets::{chip, icon};
use super::window::Main;
use crate::data::data;
use crate::days::near;
use crate::theme::{Colors, hue};
use gpui::{ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent, SharedString, Stateful, div, prelude::*, px};
use vibetasks_core::model::{Kind, Task};
use vibetasks_core::range::Range;
use vibetasks_lang::t;

impl Main {
    pub(super) fn tick(&self, task: &Task, color: Hsla, size: f32, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, done) = (task.id, task.done.is_some());
        div()
            .id(SharedString::from(format!("tick-{id}")))
            .size(px(size))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_2()
            .border_color(color)
            .cursor_pointer()
            .when(done, |tick| tick.bg(color).child(icon("check", size * 0.68, gpui::white())))
            .when(!done, |tick| tick.hover(move |style| style.bg(color.opacity(if c.dark { 0.35 } else { 0.2 }))))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                data(cx).update(cx, |data, cx| data.flip(id, cx));
            }))
    }

    pub(super) fn row(&self, task: &Task, range: Option<Range>, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let subject = task.subject.and_then(|id| data(cx).read(cx).book.subject(id)).cloned();
        let color = subject.as_ref().map_or(c.low.into(), |subject| hue(&subject.color, c));
        let (id, hover, done) = (task.id, c.hover, task.done.is_some());
        let on = self.detail.as_ref().is_some_and(|detail| detail.read(cx).id() == id);
        let day = match range {
            Some(Range::Today | Range::Tomorrow | Range::Open) => None,
            _ => task.due.map(near),
        };
        let late = range == Some(Range::Late);
        let note = task.note.lines().find(|line| !line.trim().is_empty()).map(str::to_string);
        let words = div()
            .flex_1()
            .min_w_0()
            .child(
                div().flex().items_center().gap(px(8.)).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(task.kind == Kind::Exam, |title| title.font_weight(FontWeight::SEMIBOLD))
                        .when(done, |title| title.line_through().text_color(c.low))
                        .child(task.title.clone()),
                ),
            )
            .children(note.map(|note| div().truncate().text_size(px(12.5)).line_height(px(17.)).text_color(c.low).child(note)));
        div()
            .id(("task", id))
            .min_h(px(44.))
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(on, |row| row.bg(c.soft))
            .when(!on, |row| row.hover(move |style| style.bg(hover)))
            .child(self.tick(task, color, 20., c, cx))
            .child(words)
            .when(task.kind == Kind::Exam, |row| row.child(chip(t("Exam"), c.danger.into(), c)))
            .children(subject.map(|subject| chip(subject.name, color, c)))
            .children(day.map(|day| div().flex_none().text_size(px(12.5)).text_color(if late { c.danger } else { c.mid }).child(day)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |main, event: &MouseDownEvent, _, cx| main.task_menu(id, event.position, cx)))
            .on_click(cx.listener(move |main, _, window, cx| main.pick(Some(id), window, cx)))
    }
}
