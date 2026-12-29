use super::widgets::{heading, small_icon};
use crate::days::{SHORT, month, today};
use crate::theme::Colors;
use gpui::{App, Div, FontWeight, Window, div, prelude::*, px};
use std::rc::Rc;
use vibetasks_core::Date;
use vibetasks_core::days::{month as turn, sheet};
use vibetasks_lang::t;

pub type Choose = Rc<dyn Fn(Date, bool, &mut Window, &mut App)>;

pub fn dates(first: Date, picked: Option<Date>, c: &Colors, choose: Choose) -> Div {
    let today = today();
    let step = |name: &'static str, by: i32| {
        let choose = choose.clone();
        small_icon(name, name, c).on_click(move |_, window, cx| choose(turn(first, by), false, window, cx))
    };
    let head = div()
        .flex()
        .items_center()
        .pb(px(4.))
        .child(div().flex_1().pl(px(6.)).font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).child(format!("{} {}", month(first), first.year())))
        .child(step("left", -1))
        .child(step("right", 1));
    let names = SHORT.map(|name| div().flex_1().flex().justify_center().child(heading(t(name), c)));
    let days: Vec<Date> = sheet(first).collect();
    let weeks = days.chunks(7).map(|week| {
        div().flex().children(week.iter().map(|day| {
            let (day, choose, hover) = (*day, choose.clone(), c.hover);
            let on = picked == Some(day);
            div()
                .id(("date", day.day_of_year() as usize))
                .flex_1()
                .h(px(29.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .text_size(px(12.5))
                .cursor_pointer()
                .when(day.month() != first.month(), |cell| cell.text_color(c.low).opacity(0.6))
                .when(day == today && !on, |cell| cell.text_color(c.accent).font_weight(FontWeight::BOLD))
                .when(on, |cell| cell.bg(c.main).text_color(c.on_main).font_weight(FontWeight::SEMIBOLD))
                .when(!on, |cell| cell.hover(move |style| style.bg(hover)))
                .child(day.day().to_string())
                .on_click(move |_, window, cx| choose(day, true, window, cx))
        }))
    });
    div().child(head).child(div().flex().pb(px(3.)).children(names)).children(weeks.collect::<Vec<_>>())
}
