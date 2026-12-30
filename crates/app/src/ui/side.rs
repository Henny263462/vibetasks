use super::widgets::{dot, heading, icon, small_icon, tip};
use super::window::{Main, Only, View};
use crate::data::data;
use crate::days::{near, now, today};
use crate::theme::{Colors, hue};
use gpui::{Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful, div, prelude::*, px};
use gpui_component::input::Input;
use vibetasks_core::Id;
use vibetasks_core::days::away;
use vibetasks_core::hours::clock;
use vibetasks_core::model::Subject;
use vibetasks_lang::{many, t, tf};

pub(super) const PLACES: [(View, &str, &str); 4] =
    [(View::Tasks, "task", "Tasks"), (View::Calendar, "calendar", "Calendar"), (View::Table, "table", "Timetable"), (View::Done, "checks", "Done")];

pub(super) fn line(row: Stateful<Div>, on: bool, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    row.h(px(34.))
        .pl(px(10.))
        .pr(px(9.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .cursor_pointer()
        .text_size(px(13.5))
        .text_color(if on { c.text } else { c.mid })
        .when(on, |row| row.bg(c.hover).font_weight(FontWeight::MEDIUM))
        .hover(move |style| style.bg(hover))
}

impl Main {
    fn subject_row(&self, subject: &Subject, count: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, on) = (subject.id, self.only == Some(Only::Subject(subject.id)) && self.view == View::Tasks);
        line(div().id(("own", id.short())), on, c)
            .child(div().w(px(16.)).flex().justify_center().child(dot(10., hue(&subject.color, c))))
            .child(div().flex_1().min_w_0().truncate().child(subject.name.clone()))
            .when(count > 0, |row| row.child(div().text_size(px(12.)).text_color(c.low).child(count.to_string())))
            .on_mouse_down(MouseButton::Right, cx.listener(move |main, event: &MouseDownEvent, _, cx| main.subject_menu(id, event.position, cx)))
            .on_click(cx.listener(move |main, _, window, cx| {
                let only = if on { None } else { Some(Only::Subject(id)) };
                main.go(View::Tasks, window, cx);
                main.only = only;
            }))
    }

    fn coming(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let book = &data(cx).read(cx).book;
        let (lesson, date, span) = book.frame.coming(&book.lessons, now())?;
        let subject = book.subject(lesson.subject)?;
        let minute = now().hour() as u16 * 60 + now().minute() as u16;
        let live = date == today() && span.start <= minute;
        let when = match away(today(), date) {
            0 if live => tf("Now, until {}", &[&clock(span.end)]),
            0 => tf("Next, at {}", &[&clock(span.start)]),
            _ => tf("{}, {}", &[&near(date), &clock(span.start)]),
        };
        let open = book.tasks.iter().filter(|task| task.done.is_none() && task.subject == Some(subject.id) && task.due == Some(date)).count();
        let hover = c.hover;
        let below = [lesson.room.clone(), if open > 0 { many(open, "1 task due", "{} tasks due") } else { String::new() }];
        let below = below.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" · ");
        Some(
            div()
                .id("coming")
                .p(px(11.))
                .flex()
                .flex_none()
                .gap(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(c.line)
                .bg(c.panel)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(div().w(px(4.)).rounded_full().bg(hue(&subject.color, c)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_height(px(18.))
                        .child(heading(when, c))
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(13.5)).child(subject.name.clone()))
                        .when(!below.is_empty(), |lines| lines.child(div().truncate().text_size(px(12.)).text_color(c.mid).child(below))),
                )
                .on_click(cx.listener(|main, _, window, cx| main.go(View::Table, window, cx))),
        )
    }

    pub(super) fn side(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let book = &data(cx).read(cx).book;
        let open = |id: Option<Id>| book.tasks.iter().filter(|task| task.done.is_none() && (id.is_none() || task.subject == id)).count();
        let all = open(None);
        let mut subjects: Vec<_> = book.subjects.iter().map(|subject| (subject.clone(), open(Some(subject.id)))).collect();
        subjects.sort_by_key(|(subject, _)| subject.name.to_lowercase());
        let subjects: Vec<_> = subjects.iter().map(|(subject, count)| self.subject_row(subject, *count, c, cx)).collect();
        let few = subjects.is_empty();
        let places = PLACES.map(|(view, name, label)| {
            let on = self.view == view && (view != View::Tasks || self.only.is_none());
            line(div().id(label), on, c)
                .child(icon(name, 16., if on { c.accent } else { c.low }))
                .child(div().flex_1().child(t(label)))
                .when(view == View::Tasks && all > 0, |row| row.child(div().text_size(px(12.)).text_color(c.low).child(all.to_string())))
                .on_click(cx.listener(move |main, _, window, cx| main.go(view, window, cx)))
        });
        let seeks = !self.search.read(cx).value().is_empty();
        let field = div()
            .h(px(34.))
            .mb(px(12.))
            .pl(px(9.))
            .pr(px(3.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.line)
            .bg(c.panel)
            .text_size(px(13.))
            .child(icon("search", 14., c.low))
            .child(Input::new(&self.search).appearance(false).bordered(false).focus_bordered(false))
            .when(seeks, |field| {
                field.child(small_icon("search-x", "x", c).size(px(24.)).on_click(cx.listener(|main, _, window, cx| {
                    main.search.update(cx, |search, cx| search.set_value("", window, cx));
                })))
            });
        let add = small_icon("add-subject", "plus", c).size(px(24.)).tooltip(tip(t("New subject"), ""));
        let head = div().pl(px(10.)).pr(px(5.)).pt(px(18.)).pb(px(4.)).flex().flex_none().items_center();
        let head = head
            .child(heading(t("Subjects"), c).flex_1())
            .child(add.on_click(cx.listener(|main, _, window, cx| main.edit_subject(None, window, cx))));
        let hint = div().px(px(10.)).text_size(px(12.5)).line_height(px(17.)).text_color(c.low);
        div()
            .size_full()
            .flex()
            .flex_col()
            .pl(px(8.))
            .child(field)
            .children(places)
            .child(
                div()
                    .id("subjects")
                    .flex_1()
                    .min_h_0()
                    .pb(px(8.))
                    .overflow_y_scroll()
                    .children(self.lists(c, cx))
                    .child(head)
                    .children(subjects)
                    .when(few, |list| list.child(hint.child(t("They appear here as soon as you write down a task.")))),
            )
            .children(self.coming(c, cx))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn places_are_translated() {
        assert!(super::PLACES.iter().all(|(_, _, name)| vibetasks_lang::known(name)));
    }
}
