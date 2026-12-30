use super::widgets::{dot, heading, icon, main_button, quiet_button, small_icon, tip, title};
use super::window::Main;
use crate::data::data;
use crate::days::{SHORT, brief, now, today};
use crate::theme::{Colors, colors, hue, ink};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use vibetasks_core::Date;
use vibetasks_core::days::{monday, shift, weekday};
use vibetasks_core::hours::clock;
use vibetasks_core::model::{Lesson, Week};
use vibetasks_lang::{t, tf};
use vibetasks_store::book::{Book, Change};

const LEAST: f32 = 58.;

struct Moved(Lesson, String);

impl Render for Moved {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        div().px(px(10.)).py(px(6.)).rounded(px(8.)).bg(c.main).text_color(c.on_main).text_size(px(13.)).child(self.1.clone())
    }
}

pub(super) fn week_name(week: Week) -> &'static str {
    match week {
        Week::Every => t("Every week"),
        Week::A => t("A week"),
        Week::B => t("B week"),
    }
}

impl Main {
    fn lesson_box(&self, lesson: &Lesson, date: Date, high: f32, book: &Book, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let subject = book.subject(lesson.subject)?;
        let color = hue(&subject.color, c);
        let live = date == today() && book.frame.running(&book.lessons, now()) == Some(lesson.subject) && {
            let minute = now().hour() as u16 * 60 + now().minute() as u16;
            book.frame.span(lesson).is_some_and(|span| (span.start..span.end).contains(&minute))
        };
        let tasks: Vec<_> =
            book.tasks.iter().filter(|task| task.done.is_none() && task.due == Some(date) && task.subject == Some(lesson.subject)).collect();
        let place = [lesson.room.as_str(), lesson.teacher.as_str()].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" · ");
        let (own, name, id) = (lesson.clone(), subject.name.clone(), lesson.id);
        let moved = Moved(own, name.clone());
        Some(
            div()
                .id(("lesson", id.short()))
                .absolute()
                .left(px(3.))
                .right(px(3.))
                .top(px(f32::from(lesson.hour) * high + 2.))
                .h(px(f32::from(lesson.long.max(1)) * high - 4.))
                .pl(px(16.))
                .pr(px(7.))
                .py(px(5.))
                .overflow_hidden()
                .rounded(px(8.))
                .bg(c.panel)
                .cursor_pointer()
                .child(div().absolute().inset_0().rounded(px(7.)).bg(color.opacity(if c.dark { 0.24 } else { 0.13 })))
                .child(div().absolute().left(px(5.)).top(px(6.)).bottom(px(6.)).w(px(4.)).rounded_full().bg(color))
                .when(live, |cell| cell.border_2().border_color(color))
                .child(
                    div()
                        .relative()
                        .flex()
                        .gap(px(4.))
                        .text_color(ink(color, c))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .child(div().flex_1().min_w_0().truncate().child(name))
                        .children(self.mark(&tasks, color, c)),
                )
                .when(!place.is_empty(), |cell| {
                    cell.child(div().relative().truncate().text_size(px(12.)).line_height(px(16.)).text_color(c.mid).child(place))
                })
                .on_drag(moved, |moved, _, _, cx| cx.new(|_| Moved(moved.0.clone(), moved.1.clone())))
                .on_click(cx.listener(move |main, _, window, cx| {
                    cx.stop_propagation();
                    main.edit_lesson(Some(id), 0, 0, window, cx);
                })),
        )
    }

    fn drop_lesson(&mut self, lesson: &Lesson, day: u8, hour: u8, cx: &mut Context<Self>) {
        let moved = Lesson { day, hour, ..lesson.clone() };
        let book = &data(cx).read(cx).book;
        if usize::from(moved.last()) >= book.frame.hours.len() || book.lessons.iter().any(|own| own.id != moved.id && own.meets(&moved)) {
            return self.say(t("There is already a lesson at this time."), true, cx);
        }
        if moved != *lesson {
            data(cx).update(cx, |data, cx| data.tell(t("Moved"), vec![Change::Lesson(moved)], cx));
        }
    }

    fn column(&self, day: u8, high: f32, book: &Book, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (date, rows, over) = (shift(self.week, day.into()), book.frame.hours.len(), c.pick);
        let cells: Vec<_> = (0..rows)
            .map(|hour| {
                let hover = c.hover;
                let key = SharedString::from(format!("free-{day}-{hour}"));
                div()
                    .id(key.clone())
                    .group(key.clone())
                    .h(px(high))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_t_1()
                    .border_color(c.line)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .drag_over::<Moved>(move |style, _, _, _| style.bg(over))
                    .on_drop(cx.listener(move |main, moved: &Moved, _, cx| main.drop_lesson(&moved.0, day, hour as u8, cx)))
                    .child(div().opacity(0.).group_hover(key, |style| style.opacity(1.)).child(icon("plus", 16., c.low)))
                    .on_click(cx.listener(move |main, _, window, cx| main.edit_lesson(None, day, hour as u8, window, cx)))
            })
            .collect();
        let boxes: Vec<_> =
            book.frame.day(&book.lessons, date).into_iter().filter_map(|lesson| self.lesson_box(lesson, date, high, book, c, cx)).collect();
        div().flex_1().min_w(px(92.)).relative().border_l_1().border_color(c.line).children(cells).children(boxes)
    }

    fn table_head(&self, book: &Book, c: &Colors, cx: &mut Context<Self>) -> Div {
        let week = book.frame.week(self.week);
        let step = |id: &'static str, name: &'static str, by: i32, cx: &mut Context<Self>| {
            let label = if by < 0 { t("Previous week") } else { t("Next week") };
            small_icon(id, name, c).tooltip(tip(label, "")).on_click(cx.listener(move |main, _, _, cx| {
                main.week = shift(main.week, by * 7);
                cx.notify();
            }))
        };
        let last = shift(self.week, if book.frame.weekend { 6 } else { 4 });
        let when = tf("{} to {}", &[&brief(self.week), &brief(last)]);
        let when = if week == Week::Every { when } else { format!("{when} · {}", week_name(week)) };
        div()
            .px(px(20.))
            .py(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(title(t("Timetable")))
            .child(div().flex_1().pl(px(10.)).pt(px(4.)).text_size(px(13.)).text_color(c.low).child(when))
            .child(quiet_button("this-week", t("This week"), c).h(px(32.)).px(px(12.)).mr(px(4.)).on_click(cx.listener(|main, _, _, cx| {
                main.week = monday(today());
                cx.notify();
            })))
            .child(step("week-before", "left", -1, cx))
            .child(step("week-after", "right", 1, cx))
            .child(
                small_icon("hours", "clock", c)
                    .tooltip(tip(t("Change times"), ""))
                    .on_click(cx.listener(|main, _, window, cx| main.settings(super::settings::TIMES, window, cx))),
            )
    }

    pub(super) fn table(&self, window: &Window, c: &Colors, cx: &mut Context<Self>) -> Div {
        let book = data(cx).read(cx).book.clone();
        let days = if book.frame.weekend { 7 } else { 5 };
        let room = window.viewport_size().height.as_f32() - 46. - 8. - 62. - 40. - 14.;
        let high = (room / book.frame.hours.len().max(1) as f32).clamp(LEAST, 84.);
        let names = (0..days).map(|day| {
            let date = shift(self.week, day);
            let on = date == today();
            let name = heading(format!("{} {}", t(SHORT[weekday(date) as usize]), date.day()), c).text_size(px(12.5));
            div()
                .flex_1()
                .min_w(px(92.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .when(on, |name| name.child(dot(6., c.main)))
                .child(name.when(on, |name| name.text_color(c.accent)))
        });
        let names = div().h(px(32.)).flex().flex_none().pl(px(58.)).pr(px(14.)).children(names);
        let times = book.frame.hours.iter().enumerate().map(|(index, hour)| {
            div()
                .h(px(high))
                .pt(px(6.))
                .flex()
                .flex_col()
                .items_center()
                .border_t_1()
                .border_color(c.line)
                .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).child(format!("{}", index + 1)))
                .child(div().text_size(px(11.)).line_height(px(14.)).text_color(c.low).child(clock(hour.start)))
                .child(div().text_size(px(11.)).line_height(px(14.)).text_color(c.low).child(clock(hour.end)))
        });
        let columns: Vec<_> = (0..days as u8).map(|day| self.column(day, high, &book, c, cx)).collect();
        let grid = div().flex().pr(px(14.)).child(div().w(px(58.)).flex_none().children(times)).children(columns);
        let hint = book.lessons.is_empty().then(|| {
            let add = main_button("first-lesson", t("Add a lesson"), c)
                .on_click(cx.listener(|main, _, window, cx| main.edit_lesson(None, 0, 0, window, cx)));
            let text = t("Click a free field to add a lesson. Then new homework lands on the next lesson by itself.");
            div()
                .flex_none()
                .mx(px(20.))
                .mb(px(12.))
                .p(px(14.))
                .flex()
                .items_center()
                .gap(px(16.))
                .rounded(px(10.))
                .bg(c.soft)
                .child(div().flex_1().child(text))
                .child(add)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.table_head(&book, c, cx))
            .children(hint)
            .child(names)
            .child(div().id("table").flex_1().min_h_0().overflow_y_scroll().child(grid))
    }
}
