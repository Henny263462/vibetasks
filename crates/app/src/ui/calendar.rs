use super::widgets::{heading, icon, quiet_button, small_icon, tip, title};
use super::window::Main;
use crate::data::data;
use crate::days::{SHORT, long, month, today};
use crate::theme::{Colors, hue, ink};
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px};
use vibetasks_core::Date;
use vibetasks_core::days::{month as turn, sheet};
use vibetasks_core::hours::clock;
use vibetasks_core::model::{Kind, Task};
use vibetasks_core::range::sort;
use vibetasks_lang::t;
use vibetasks_store::book::Book;

const SHOWN: usize = 3;

fn due(book: &Book, date: Date) -> Vec<Task> {
    let mut tasks: Vec<_> = book.tasks.iter().filter(|task| task.due == Some(date) && !task.hidden).cloned().collect();
    sort(&mut tasks);
    tasks.sort_by_key(|task| task.done.is_some());
    tasks
}

impl Main {
    fn turn(&mut self, by: i32, cx: &mut Context<Self>) {
        let today = today();
        self.month = if by == 0 { today.first_of_month() } else { turn(self.month, by) };
        self.day = if self.month == today.first_of_month() { today } else { self.month };
        cx.notify();
    }

    fn cell(&self, index: usize, date: Date, book: &Book, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (is_today, on, own) = (date == today(), date == self.day, date.month() == self.month.month());
        let (here, hover) = (due(book, date), c.hover);
        let number = div().size(px(24.)).flex().flex_none().items_center().justify_center().rounded_full().text_size(px(12.5));
        let number = number.child(date.day().to_string());
        let number = if is_today { number.bg(c.main).text_color(c.on_main).font_weight(FontWeight::SEMIBOLD) } else { number };
        let line = |task: &Task| {
            let color = task.subject.and_then(|id| book.subject(id)).map_or(c.low.into(), |subject| hue(&subject.color, c));
            div()
                .px(px(5.))
                .flex_none()
                .rounded(px(4.))
                .bg(color.opacity(if c.dark { 0.25 } else { 0.14 }))
                .text_color(ink(color, c))
                .text_size(px(11.5))
                .line_height(px(17.))
                .truncate()
                .when(task.kind == Kind::Exam, |line| line.bg(color).text_color(gpui::white()).font_weight(FontWeight::SEMIBOLD))
                .when(task.done.is_some(), |line| line.line_through().opacity(0.55))
                .child(task.title.clone())
        };
        div()
            .id(("day", index))
            .flex_1()
            .min_w_0()
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_hidden()
            .when(index % 7 > 0, |cell| cell.border_l_1())
            .border_color(c.line)
            .cursor_pointer()
            .when(on, |cell| cell.bg(c.soft))
            .when(!own, |cell| cell.opacity(0.5))
            .hover(move |style| if on { style } else { style.bg(hover) })
            .child(number)
            .children(here.iter().take(SHOWN).map(line))
            .when(here.len() > SHOWN, |cell| {
                cell.child(div().px(px(5.)).text_size(px(11.)).text_color(c.low).child(format!("+{}", here.len() - SHOWN)))
            })
            .on_click(cx.listener(move |main, _, window, cx| {
                main.day = date;
                main.pick(None, window, cx);
            }))
    }

    fn agenda(&self, book: &Book, c: &Colors, cx: &mut Context<Self>) -> Div {
        let tasks: Vec<_> = due(book, self.day).iter().map(|task| self.row(task, Some(vibetasks_core::range::Range::Today), c, cx)).collect();
        let lessons = book.frame.day(&book.lessons, self.day).into_iter().filter_map(|lesson| {
            let (subject, span) = (book.subject(lesson.subject)?, book.frame.span(lesson)?);
            let color = hue(&subject.color, c);
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(13.))
                    .child(div().w(px(38.)).text_color(c.low).text_size(px(12.)).child(clock(span.start)))
                    .child(div().w(px(4.)).h(px(18.)).rounded_full().bg(color))
                    .child(div().flex_1().min_w_0().truncate().child(subject.name.clone()))
                    .child(div().text_color(c.low).text_size(px(12.)).child(lesson.room.clone())),
            )
        });
        let lessons: Vec<_> = lessons.collect();
        let (free, quiet) = (lessons.is_empty(), tasks.is_empty());
        let part = |name: &'static str| div().px(px(16.)).pt(px(14.)).pb(px(5.)).child(heading(name, c));
        let body = div()
            .id("agenda")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(part(t("Due")))
            .child(div().px(px(5.)).children(tasks))
            .when(quiet, |body| body.child(div().px(px(16.)).text_size(px(13.)).text_color(c.low).child(t("Nothing is due."))))
            .when(!free, |body| body.child(part(t("Lessons"))).child(div().px(px(16.)).flex().flex_col().gap(px(6.)).children(lessons)));
        div()
            .w(px(340.))
            .h_full()
            .flex_none()
            .border_l_1()
            .border_color(c.line)
            .pb(px(14.))
            .flex()
            .flex_col()
            .child(div().px(px(16.)).pt(px(20.)).pb(px(12.)).font_weight(FontWeight::SEMIBOLD).child(long(self.day)))
            .child(div().px(px(14.)).child(self.quick.clone()))
            .child(body)
    }

    pub(super) fn calendar(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let book = data(cx).read(cx).book.clone();
        let days: Vec<Date> = sheet(self.month).collect();
        let weeks: Vec<_> = days
            .chunks(7)
            .enumerate()
            .map(|(week, dates)| {
                let days: Vec<_> = dates.iter().enumerate().map(|(day, date)| self.cell(week * 7 + day, *date, &book, c, cx)).collect();
                div().flex_1().min_h_0().flex().border_t_1().border_color(c.line).children(days)
            })
            .collect();
        let step = |id: &'static str, name: &'static str, by: i32, cx: &mut Context<Self>| {
            let label = if by < 0 { t("Previous month") } else { t("Next month") };
            small_icon(id, name, c).tooltip(tip(label, "")).on_click(cx.listener(move |main, _, _, cx| main.turn(by, cx)))
        };
        let head = div()
            .px(px(20.))
            .py(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(title(format!("{} {}", month(self.month), self.month.year())).flex_1())
            .child(quiet_button("today", t("Today"), c).h(px(32.)).px(px(12.)).mr(px(4.)).on_click(cx.listener(|main, _, _, cx| main.turn(0, cx))))
            .child(step("before", "left", -1, cx))
            .child(step("after", "right", 1, cx));
        let names = div().flex().flex_none().pb(px(5.)).children(SHORT.map(|name| div().flex_1().pl(px(10.)).child(heading(t(name), c))));
        div()
            .size_full()
            .flex()
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().child(head).child(names).children(weeks))
            .when(self.detail.is_none(), |body| body.child(self.agenda(&book, c, cx)))
    }

    pub(super) fn mark(&self, tasks: &[&Task], color: gpui::Hsla, c: &Colors) -> Option<Div> {
        let exam = tasks.iter().any(|task| task.kind == Kind::Exam);
        let sign = div().h(px(17.)).px(px(5.)).flex().flex_none().items_center().gap(px(3.)).rounded(px(5.)).bg(color).text_size(px(11.));
        let sign = sign.text_color(gpui::white()).font_weight(FontWeight::SEMIBOLD).line_height(px(17.));
        let open = tasks.len();
        (open > 0).then(|| {
            sign.child(icon(if exam { "flag" } else { "task" }, 11., gpui::white())).child(open.to_string()).when(c.dark, |sign| sign.opacity(0.9))
        })
    }
}
