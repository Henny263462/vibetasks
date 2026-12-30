use super::covers::Question;
use super::widgets::{empty, heading, quiet_button, title};
use super::window::Main;
use crate::data::data;
use crate::days::near;
use crate::theme::Colors;
use gpui::{Context, Div, div, prelude::*, px};
use vibetasks_core::model::Task;
use vibetasks_lang::{many, t};
use vibetasks_store::book::Change;

impl Main {
    fn past(&self, cx: &Context<Self>) -> Vec<Task> {
        let mut tasks: Vec<Task> = data(cx).read(cx).book.tasks.iter().filter(|task| task.done.is_some() && !task.hidden).cloned().collect();
        tasks.sort_by_key(|task| std::cmp::Reverse(task.done));
        tasks
    }

    fn ask_clear(&mut self, cx: &mut Context<Self>) {
        let tasks = self.past(cx);
        self.question = Some(Question {
            title: t("Delete all done tasks?").into(),
            text: many(tasks.len(), "1 task is deleted.", "{} tasks are deleted."),
            yes: t("Delete").into(),
            act: std::rc::Rc::new(move |_, cx| {
                let clear = |task: &Task| match task.list {
                    Some(_) => Change::Task(Task { hidden: true, ..task.clone() }),
                    None => Change::NoTask(task.id),
                };
                let changes = tasks.iter().map(clear).collect();
                data(cx).update(cx, |data, cx| data.tell(t("Deleted"), changes, cx));
            }),
        });
        cx.notify();
    }

    pub(super) fn done(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let tasks = self.past(cx);
        let quiet = tasks.is_empty();
        let head = div().px(px(28.)).pt(px(18.)).pb(px(4.)).flex().flex_none().items_center().child(title(t("Done")).flex_1()).when(!quiet, |head| {
            let clear = quiet_button("clear", t("Delete all"), c).h(px(32.)).px(px(12.));
            head.child(clear.on_click(cx.listener(|main, _, _, cx| main.ask_clear(cx))))
        });
        let mut last = None;
        let mut rows = Vec::new();
        for task in &tasks {
            let day = task.done.map(|done| done.date());
            if day != last {
                last = day;
                rows.extend(day.map(|day| div().px(px(12.)).pt(px(16.)).pb(px(4.)).child(heading(near(day), c)).into_any_element()));
            }
            rows.push(self.row(task, None, c, cx).into_any_element());
        }
        let list = div().id("done").flex_1().min_h_0().px(px(16.)).pb(px(20.)).overflow_y_scroll().children(rows);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(head)
            .child(list.when(quiet, |list| list.child(empty("checks", t("Tasks you have ticked off are kept here."), c))))
    }
}
