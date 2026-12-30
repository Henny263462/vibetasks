use super::account::Account;
use super::bar::control;
use super::hours::Times;
use super::widgets::{heading, icon};
use super::window::Main;
use crate::data::data;
use crate::link::link;
use crate::renew::{VERSION, renew};
use crate::shelf::shelf;
use crate::theme::{Colors, FONT, colors};
use gpui::{Context, Div, Entity, FocusHandle, FontWeight, SharedString, Subscription, WeakEntity, Window, WindowControlArea, div, prelude::*, px};
use std::cell::RefCell;
use vibetasks_lang::t;

const PARTS: &[(&str, &str)] = &[
    ("gear", "General"),
    ("table", "Timetable"),
    ("bell", "Reminders"),
    ("cloud", "Sync"),
    ("folder", "Your data"),
    ("sync", "Updates"),
    ("info", "About VibeTasks"),
];
pub const TIMES: usize = 1;
pub const SYNC: usize = 3;

pub struct Settings {
    pub(super) part: usize,
    pub(super) focus: FocusHandle,
    pub(super) main: WeakEntity<Main>,
    pub(super) times: Option<Times>,
    pub(super) account: Option<Entity<Account>>,
    pub(super) note: RefCell<Option<(String, bool)>>,
    _watch: [Subscription; 4],
}

impl Settings {
    pub fn new(part: usize, main: WeakEntity<Main>, cx: &mut Context<Self>) -> Self {
        let watch = [
            cx.observe(&shelf(cx), |_, _, cx| cx.notify()),
            cx.observe(&renew(cx), |_, _, cx| cx.notify()),
            cx.observe(&data(cx), |_, _, cx| cx.notify()),
            cx.observe(&link(cx), |_, _, cx| cx.notify()),
        ];
        Self { part, main, focus: cx.focus_handle(), times: None, account: None, note: RefCell::default(), _watch: watch }
    }

    pub(super) fn line(&self, title: impl Into<SharedString>, note: impl Into<SharedString>, c: &Colors, control: impl IntoElement) -> Div {
        let (title, note) = (title.into(), note.into());
        div()
            .py(px(13.))
            .flex()
            .items_center()
            .gap(px(20.))
            .border_b_1()
            .border_color(c.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .when(!note.is_empty(), |text| text.child(div().text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(note))),
            )
            .child(control)
    }

    pub(super) fn text(&self, lines: &[&str], c: &Colors) -> Div {
        div()
            .pt(px(6.))
            .flex()
            .flex_col()
            .gap(px(11.))
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(c.mid)
            .children(lines.iter().map(|line| div().child(line.to_string())))
    }

    fn part(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        match self.part {
            0 => self.general(c, cx),
            TIMES => self.lessons(c, cx),
            2 => self.reminders(c, cx),
            SYNC => self.sync(c, cx),
            4 => self.depot(c, cx),
            5 => self.updates(c, cx),
            _ => self.text(
                &[
                    &format!("VibeTasks {VERSION}"),
                    t("Free software under the AGPL 3.0, written entirely in Rust."),
                    t("Your tasks and your timetable are stored in a database on this computer. An account is not needed."),
                    t("It asks GitHub for new versions. You can turn that off under Updates. Your tasks only leave this computer if you sign in under Sync, and then encrypted."),
                    t("Font: Inter (SIL Open Font License). Icons: Lucide (ISC)."),
                ],
                c,
            ),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if self.part == TIMES {
            self.times_ready(window, cx);
        }
        if self.part == SYNC {
            self.account_ready(window, cx);
        }
        let hover = c.hover;
        let parts: Vec<_> = PARTS
            .iter()
            .enumerate()
            .map(|(index, (name, label))| {
                let on = index == self.part;
                div()
                    .id(("part", index))
                    .h(px(34.))
                    .px(px(11.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .text_color(if on { c.text } else { c.mid })
                    .when(on, |row| row.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(icon(name, 16., if on { c.accent } else { c.low }))
                    .child(t(label))
                    .on_click(cx.listener(move |settings, _, _, cx| {
                        settings.part = index;
                        cx.notify();
                    }))
            })
            .collect();
        div()
            .size_full()
            .flex()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .child(
                div()
                    .w(px(205.))
                    .h_full()
                    .flex_none()
                    .p(px(12.))
                    .child(
                        div()
                            .h(px(38.))
                            .px(px(11.))
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .child(heading(t("Settings"), &c)),
                    )
                    .children(parts),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(c.panel)
                    .border_l_1()
                    .border_color(c.line)
                    .child(
                        div()
                            .h(px(46.))
                            .flex()
                            .flex_none()
                            .child(
                                div()
                                    .flex_1()
                                    .pl(px(26.))
                                    .flex()
                                    .items_center()
                                    .window_control_area(WindowControlArea::Drag)
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(PARTS[self.part].1)),
                            )
                            .child(control("min", WindowControlArea::Min, &c))
                            .child(control("x", WindowControlArea::Close, &c)),
                    )
                    .child(div().id(("body", self.part)).flex_1().min_h_0().px(px(26.)).pb(px(20.)).overflow_y_scroll().child(self.part(&c, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parts_are_translated() {
        assert!(super::PARTS.iter().all(|(_, name)| vibetasks_lang::known(name)));
    }
}
