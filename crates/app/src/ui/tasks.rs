use super::widgets::{empty, heading, icon, pill, small_icon, tip, title};
use super::window::{Main, Only};
use crate::data::data;
use crate::days::today;
use crate::theme::Colors;
use gpui::{Context, Div, div, prelude::*, px};
use vibetasks_core::model::{Kind, Task};
use vibetasks_core::range::{RANGES, Range, sort};
use vibetasks_lang::{many, t, tf};

impl Main {
    fn seen(&self, done: bool, cx: &Context<Self>) -> Vec<Task> {
        let book = &data(cx).read(cx).book;
        let seek = self.search.read(cx).value().to_string();
        let name = |task: &Task| task.subject.and_then(|id| book.subject(id)).map_or("", |subject| subject.name.as_str());
        let mut tasks: Vec<Task> = book
            .tasks
            .iter()
            .filter(|task| {
                task.done.is_some() == done
                    && !task.hidden
                    && self.only.is_none_or(|only| match only {
                        Only::Subject(id) => task.subject == Some(id),
                        Only::List(id) => task.list == Some(id),
                    })
            })
            .filter(|task| (!self.exams || task.kind == Kind::Exam) && task.fits(&seek, name(task)))
            .cloned()
            .collect();
        sort(&mut tasks);
        tasks
    }

    fn group(&self, range: Range, tasks: Vec<&Task>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let rows: Vec<_> = tasks.iter().map(|task| self.row(task, Some(range), c, cx)).collect();
        let name = heading(t(range.name()), c).when(range == Range::Late, |name| name.text_color(c.danger));
        let head = div().px(px(12.)).pt(px(16.)).pb(px(4.)).flex().gap(px(7.)).child(name);
        div().child(head.child(heading(rows.len().to_string(), c).opacity(0.7))).children(rows)
    }

    fn nothing(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let seeks = !self.search.read(cx).value().trim().is_empty();
        let fresh = data(cx).read(cx).book.is_empty();
        if fresh && !seeks {
            let ideas = [t("Math p. 42 no. 3 by Friday"), t("English test on 14 January"), t("Vocabulary for Latin next lesson")];
            let rows = ideas.into_iter().enumerate().map(|(index, idea)| {
                pill(("idea", index), idea, false, c).on_click(cx.listener(move |main, _, window, cx| {
                    let input = main.quick.read(cx).input.clone();
                    input.update(cx, |input, cx| {
                        input.set_value(idea, window, cx);
                        input.focus(window, cx);
                    });
                }))
            });
            let rows: Vec<_> = rows.collect();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(9.))
                .child(icon("task", 32., c.main))
                .child(div().pt(px(4.)).text_size(px(16.)).font_weight(gpui::FontWeight::SEMIBOLD).child(t("What do you have to do?")))
                .child(
                    div()
                        .max_w(px(400.))
                        .pb(px(6.))
                        .text_center()
                        .text_size(px(13.5))
                        .text_color(c.mid)
                        .child(t("Just write it down. Subject, date and exams are recognized while you type.")),
                )
                .children(rows);
        }
        let text = if seeks { t("Nothing matches your search.") } else { t("Everything done. Enjoy your free time!") };
        empty(if seeks { "search" } else { "checks" }, text, c)
    }

    pub(super) fn tasks(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let tasks = self.seen(false, cx);
        let seeks = !self.search.read(cx).value().trim().is_empty();
        let past = if seeks { self.seen(true, cx) } else { Vec::new() };
        let today = today();
        let book = &data(cx).read(cx).book;
        let list = if let Some(Only::List(id)) = self.only { book.list(id).cloned() } else { None };
        let subject = if let Some(Only::Subject(id)) = self.only { book.subject(id) } else { None };
        let only = subject.map(|subject| subject.name.clone()).or_else(|| list.as_ref().map(|list| list.name.clone()));
        let name = only.clone().unwrap_or_else(|| t("Tasks").to_string());
        let shares = list.as_ref().filter(|list| !list.gone).map(|list| list.id);
        let due = tasks.iter().filter(|task| task.due.is_some_and(|due| due <= today)).count();
        let count = match (tasks.len(), due) {
            (0, _) => String::new(),
            (all, 0) => many(all, "1 open", "{} open"),
            (all, due) => tf("{}, {} due", &[&many(all, "1 open", "{} open"), &due]),
        };
        let exams = pill("exams", t("Only exams"), self.exams, c).on_click(cx.listener(|main, _, _, cx| {
            main.exams ^= true;
            cx.notify();
        }));
        let head = div()
            .px(px(28.))
            .pt(px(18.))
            .pb(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .child(title(name))
            .child(div().flex_1().pt(px(4.)).text_size(px(13.)).text_color(c.low).child(count))
            .child(exams)
            .children(shares.map(|id| {
                let button = small_icon("share", "users", c).tooltip(tip(t("Members and links"), ""));
                button.on_click(cx.listener(move |main, _, window, cx| main.share(id, window, cx)))
            }))
            .children(only.map(|only| {
                small_icon("only-x", "x", c).tooltip(tip(tf("Show more than {}", &[&only]), "")).on_click(cx.listener(|main, _, _, cx| {
                    main.only = None;
                    cx.notify();
                }))
            }));
        let note = list.and_then(|list| self.list_note(&list, c, cx));
        let groups: Vec<_> = RANGES
            .into_iter()
            .filter_map(|range| {
                let own: Vec<_> = tasks.iter().filter(|task| Range::of(task.due, today) == range).collect();
                (!own.is_empty()).then(|| self.group(range, own, c, cx))
            })
            .collect();
        let past: Vec<_> = past.iter().map(|task| self.row(task, None, c, cx)).collect();
        let quiet = groups.is_empty() && past.is_empty();
        let list = div()
            .id("tasks")
            .flex_1()
            .min_h_0()
            .px(px(16.))
            .pb(px(20.))
            .overflow_y_scroll()
            .children(groups)
            .when(!past.is_empty(), |list| list.child(div().px(px(12.)).pt(px(16.)).pb(px(4.)).child(heading(t("Done"), c))).children(past))
            .when(quiet, |list| list.child(self.nothing(c, cx)));
        let field = div().px(px(28.)).flex_none();
        let field = match note {
            Some(note) => field.child(note),
            None => field.child(self.quick.clone()),
        };
        div().size_full().flex().flex_col().child(head).child(field).child(list)
    }
}
