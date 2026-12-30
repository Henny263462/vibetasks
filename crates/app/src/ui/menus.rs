use super::covers::{Menu, Question, Row};
use super::window::Main;
use crate::data::data;
use crate::days::today;
use gpui::{Context, Pixels, Point};
use vibetasks_core::days::shift;
use vibetasks_core::model::{Kind, Task};
use vibetasks_core::{Date, Id};
use vibetasks_lang::{many, t, tf};
use vibetasks_store::book::Change;

impl Main {
    pub(super) fn task_menu(&mut self, id: Id, at: Point<Pixels>, cx: &mut Context<Self>) {
        let state = data(cx).read(cx);
        let Some(task) = state.book.task(id).cloned() else { return };
        let next = state.next(task.subject);
        let done = task.done.is_some();
        let day = |icon, name: String, due: Option<Date>| {
            Row::new(icon, name, move |_, cx| data(cx).update(cx, |data, cx| data.due(id, due, cx))).on(task.due == due)
        };
        let kind = match task.kind {
            Kind::Task => (Kind::Exam, "flag", t("This is an exam")),
            Kind::Exam => (Kind::Task, "task", t("This is homework")),
        };
        let other = Task { kind: kind.0, ..task.clone() };
        let mut rows = vec![Row::new(if done { "undo" } else { "check" }, if done { t("Not done yet") } else { t("Done") }, move |_, cx| {
            data(cx).update(cx, |data, cx| data.flip(id, cx));
        })];
        let edits = state.book.may_edit(&task);
        if !done && edits {
            rows.push(day("sun", t("Today").into(), Some(today())));
            rows.push(day("right", t("Tomorrow").into(), Some(shift(today(), 1))));
            rows.extend(next.map(|next| day("table", tf("Next lesson, {}", &[&crate::days::exact(next)]), Some(next))));
            rows.push(day("circle", t("No date").into(), None));
            rows.push(Row::new(kind.1, kind.2, move |_, cx| {
                let task = other.clone();
                data(cx).update(cx, |data, cx| drop(data.make(vec![Change::Task(task)], cx)));
            }));
        }
        if edits {
            rows.push(Row::new("trash", t("Delete"), move |_, cx| data(cx).update(cx, |data, cx| data.remove(id, cx))).bad());
        }
        self.menu = Some(Menu { at, rows });
        cx.notify();
    }

    pub(super) fn subject_menu(&mut self, id: Id, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (edit, gone) = (cx.weak_entity(), cx.weak_entity());
        let guest = data(cx).read(cx).book.subject(id).is_some_and(|subject| subject.guest);
        let mut rows = vec![
            Row::new("edit", t("Edit"), move |window, cx| {
                let _ = edit.update(cx, |main, cx| main.edit_subject(Some(id), window, cx));
            }),
            Row::new("trash", t("Delete"), move |_, cx| {
                let _ = gone.update(cx, |main, cx| main.ask_subject(id, cx));
            })
            .bad(),
        ];
        if guest {
            rows.pop();
        }
        self.menu = Some(Menu { at, rows });
        cx.notify();
    }

    pub(super) fn ask_subject(&mut self, id: Id, cx: &mut Context<Self>) {
        let book = &data(cx).read(cx).book;
        let Some(subject) = book.subject(id) else { return };
        let lessons = book.lessons.iter().filter(|lesson| lesson.subject == id).count();
        let text = match lessons {
            0 => t("Its tasks stay, but without a subject.").to_string(),
            count => format!("{} {}", t("Its tasks stay, but without a subject."), many(count, "1 lesson is deleted.", "{} lessons are deleted.")),
        };
        self.question = Some(Question {
            title: tf("Delete {}?", &[&subject.name]),
            text,
            yes: t("Delete").into(),
            act: std::rc::Rc::new(move |_, cx| {
                data(cx).update(cx, |data, cx| data.tell(t("Deleted"), data.book.drop_subject(id), cx));
            }),
        });
        cx.notify();
    }
}
