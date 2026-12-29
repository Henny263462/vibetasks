use super::settings::Settings;
use super::widgets::{choice, choices, field, link, small_icon};
use crate::data::data;
use crate::days::today;
use crate::theme::Colors;
use gpui::{Context, Div, Entity, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::hours::{Hour, MOST, clock, next, read, sound};
use vibetasks_core::model::Week;
use vibetasks_core::plan::Frame;
use vibetasks_lang::t;
use vibetasks_store::book::Change;

pub struct Times {
    from: Vec<Hour>,
    rows: Vec<[Entity<InputState>; 2]>,
    bad: bool,
    _watch: Vec<Subscription>,
}

impl Settings {
    pub(super) fn times_ready(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hours = data(cx).read(cx).book.frame.hours.clone();
        if self.times.as_ref().is_some_and(|times| times.from == hours) {
            return;
        }
        let mut watch = Vec::new();
        let rows = hours.iter().map(|hour| {
            [hour.start, hour.end].map(|time| {
                let state = cx.new(|cx| InputState::new(window, cx).default_value(clock(time)));
                watch.push(cx.subscribe(&state, |settings, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                        settings.times_typed(cx);
                    }
                }));
                state
            })
        });
        let rows = rows.collect();
        self.times = Some(Times { from: hours, rows, bad: false, _watch: watch });
    }

    fn frame(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Frame)) {
        data(cx).update(cx, |data, cx| {
            let mut frame = data.book.frame.clone();
            change(&mut frame);
            if frame != data.book.frame {
                data.make(vec![Change::Frame(frame)], cx);
            }
        });
    }

    fn times_typed(&mut self, cx: &mut Context<Self>) {
        let Some(times) = &mut self.times else { return };
        let time = |state: &Entity<InputState>| read(&state.read(cx).value());
        let hours: Option<Vec<Hour>> = times.rows.iter().map(|[start, end]| Some(Hour { start: time(start)?, end: time(end)? })).collect();
        let hours = hours.filter(|hours| sound(hours));
        times.bad = hours.is_none();
        if let Some(hours) = hours {
            self.frame(cx, |frame| frame.hours = hours);
        }
        cx.notify();
    }

    fn row(&self, index: usize, last: bool, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let [start, end] = self.times.as_ref()?.rows.get(index)?;
        let used = data(cx).read(cx).book.lessons.iter().any(|lesson| usize::from(lesson.last()) >= index);
        let cut = small_icon("cut-hour", "x", c).on_click(cx.listener(move |settings, _, _, cx| {
            settings.frame(cx, |frame| frame.hours.truncate(index));
        }));
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(div().w(px(26.)).text_color(c.mid).child(format!("{}.", index + 1)))
                .child(field(start, c).w(px(84.)).h(px(34.)))
                .child(div().text_color(c.low).child("–"))
                .child(field(end, c).w(px(84.)).h(px(34.)))
                .when(last && index > 0 && !used, |row| row.child(cut)),
        )
    }

    pub(super) fn lessons(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let frame = data(cx).read(cx).book.frame.clone();
        let count = frame.hours.len();
        let rows: Vec<_> = (0..count).filter_map(|index| self.row(index, index + 1 == count, c, cx)).collect();
        let weekend = [(t("On"), true), (t("Off"), false)].map(|(label, new)| {
            choice(label, frame.weekend == new, c).on_click(cx.listener(move |settings, _, _, cx| settings.frame(cx, |frame| frame.weekend = new)))
        });
        let now = frame.week(today());
        let weeks = [(t("Off"), Week::Every), (t("A week"), Week::A), (t("B week"), Week::B)].map(|(label, new)| {
            choice(label, now == new, c).on_click(cx.listener(move |settings, _, _, cx| settings.frame(cx, |frame| frame.turn(today(), new))))
        });
        let add = link("add-hour", t("Add a lesson time"), c).text_color(c.accent).on_click(cx.listener(move |settings, _, _, cx| {
            settings.frame(cx, |frame| frame.hours.push(next(&frame.hours)));
        }));
        let bad = self.times.as_ref().is_some_and(|times| times.bad);
        div()
            .child(self.line(
                t("A and B weeks"),
                t("Choose which week it is now. Then lessons can take place every other week."),
                c,
                choices(c).children(weeks),
            ))
            .child(self.line(t("Saturday and Sunday"), t("Shows the weekend in the timetable."), c, choices(c).children(weekend)))
            .child(self.line(t("Lesson times"), t("Enter saves a time."), c, div()).border_0())
            .child(div().flex().flex_col().gap(px(7.)).children(rows))
            .when(bad, |body| {
                body.child(
                    div()
                        .pt(px(10.))
                        .text_size(px(13.))
                        .text_color(c.danger)
                        .child(t("Not saved yet: the times must follow one another, for example 08:00 to 08:45.")),
                )
            })
            .when(count < MOST, |body| body.child(div().pt(px(12.)).flex().child(add)))
    }
}
