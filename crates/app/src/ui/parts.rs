use super::form::{Back, Form, Forth, HIGH, PLACE, Step, VIEW};
use super::widgets::{chip, dot, pill, small_icon, tip};
use crate::days::{SHORT, exact, month, today};
use crate::theme::{Colors, colors};
use gpui::{Context, Div, FontWeight, Stateful, Window, div, point, prelude::*, px};
use gpui_component::input::{IndentInline, Input, OutdentInline, Textarea};
use vibetasks_core::days::{monday, shift};
use vibetasks_core::model::Kind;
use vibetasks_lang::t;

const KINDS: [(&str, Kind); 2] = [("Homework", Kind::Task), ("Exam", Kind::Exam)];
const SLIDE: f32 = 18.;

impl Form {
    pub(super) fn name(&self) -> &'static str {
        match self.step {
            Step::Title => t("New task"),
            Step::Note => t("Notes"),
            Step::Subject => t("Subject"),
            Step::Others => t("Other subject"),
            Step::Due => t("Due"),
            Step::Day => month(self.day),
            Step::List => t("List"),
        }
    }

    fn choices(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let mark = div().absolute().top(px(self.mark.now())).left_0().w_full().h(px(HIGH)).rounded(px(8.)).bg(c.soft);
        let rows = self.rows.iter().enumerate().map(|(at, row)| {
            let (on, act, text) = (at == self.at, row.act, c.text);
            div()
                .id(("row", at))
                .h(px(HIGH))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(9.))
                .text_size(px(13.5))
                .text_color(if on { c.accent } else { c.mid })
                .when(on, |line| line.font_weight(FontWeight::MEDIUM))
                .when(!on, |line| line.hover(move |style| style.text_color(text)))
                .cursor_pointer()
                .children(row.color.map(|color| dot(8., color)))
                .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
                .child(div().flex_none().text_size(px(12.)).font_weight(FontWeight::NORMAL).text_color(c.low).child(row.hint.clone()))
                .on_click(cx.listener(move |form, _, window, cx| form.take(act, window, cx)))
        });
        let all = div().relative().flex().flex_col().child(mark).children(rows);
        div().id("rows").max_h(px(VIEW)).overflow_y_scroll().track_scroll(&self.scroll).child(all)
    }

    fn days(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (first, now) = (monday(self.day), today());
        let turn = |name: &'static str, label: &'static str, by: i32, cx: &mut Context<Self>| {
            let button = small_icon(name, name, c).h(px(44.)).w(px(26.)).tooltip(tip(label, ""));
            button.on_click(cx.listener(move |form, _, _, cx| {
                form.day = shift(form.day, by);
                cx.notify();
            }))
        };
        let week: Vec<_> = (0..7)
            .map(|by| {
                let (day, hover) = (shift(first, by), c.hover);
                let on = day == self.day;
                div()
                    .id(("day", by as usize))
                    .flex_1()
                    .h(px(44.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .line_height(px(17.))
                    .cursor_pointer()
                    .when(on, |cell| cell.bg(c.soft).text_color(c.accent))
                    .when(!on, |cell| cell.hover(move |style| style.bg(hover)).text_color(if day == now { c.accent } else { c.text }))
                    .child(div().text_size(px(11.)).child(t(SHORT[by as usize])))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(day.day().to_string()))
                    .on_click(cx.listener(move |form, _, window, cx| {
                        form.day = day;
                        form.next(window, cx);
                    }))
            })
            .collect();
        let (left, right) = (turn("left", t("Previous week"), -7, cx), turn("right", t("Next week"), 7, cx));
        div().flex().items_center().gap(px(2.)).child(left).children(week).child(right)
    }

    fn head(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let found = self.found(cx);
        let subject = self.wish.subject.filter(Option::is_some).and_then(|pick| self.subject_row(pick, cx));
        let due = self.wish.when.and(found.due).filter(|_| self.step != Step::Due && self.step != Step::Day);
        let title = div().id("title").min_w_0().truncate().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).cursor_pointer();
        let title = title.child(found.title).on_click(cx.listener(|form, _, window, cx| form.home(window, cx)));
        div()
            .pb(px(8.))
            .px(px(3.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(title)
            .when(found.kind == Kind::Exam, |line| line.child(chip(t("Exam"), c.danger.into(), c)))
            .children(subject.map(|row| chip(row.name, row.color.unwrap_or(c.low.into()), c)))
            .children(due.map(|due| chip(exact(due), c.mid.into(), c)))
    }

    fn body(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        match self.step {
            Step::Title => {
                let kind = self.found(cx).kind;
                let kinds =
                    KINDS.map(|(name, own)| pill(name, t(name), own == kind, c).on_click(cx.listener(move |form, _, _, cx| form.set_kind(own, cx))));
                let line = div().h(px(42.)).flex().items_center().text_size(px(19.));
                let input = Input::new(&self.title).appearance(false).bordered(false).focus_bordered(false).px(px(3.)).text_size(px(19.));
                div().child(line.child(input)).child(div().pt(px(6.)).flex().gap(px(5.)).children(kinds))
            }
            Step::Note => {
                let note = Textarea::new(&self.note).appearance(false).bordered(false).h(gpui::relative(1.));
                div().child(div().h(px(76.)).text_size(px(13.5)).child(note))
            }
            Step::Day => div().child(self.days(c, cx)),
            _ => div().child(self.choices(c, cx)),
        }
    }

    fn foot(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let cap = |keys: &'static str, text: &'static str| {
            let key = div().px(px(5.)).rounded(px(5.)).bg(c.hover).text_size(px(11.)).line_height(px(17.)).child(keys);
            div().flex().flex_none().items_center().gap(px(5.)).child(key).child(text)
        };
        let (last, text) = (self.is_last(cx), c.text);
        let tab = (self.step != Step::Note).then(|| cap("Tab", t("Change")));
        let next = cap("Enter", if last { t("Save") } else { t("Next") }).id("next").cursor_pointer().hover(move |style| style.text_color(text));
        div()
            .pt(px(10.))
            .px(px(3.))
            .flex()
            .items_center()
            .gap(px(13.))
            .text_size(px(12.))
            .text_color(c.low)
            .children(tab)
            .when(self.step == Step::Day, |foot| foot.child(cap("↑ ↓", t("Week"))))
            .child(next.on_click(cx.listener(|form, _, window, cx| form.next(window, cx))))
            .child(cap("Esc", if self.step == Step::Title { t("Close") } else { t("Back") }))
    }

    fn move_on(&mut self, window: &Window) {
        if let Some(roll) = &self.roll {
            self.scroll.set_offset(point(px(0.), px(-roll.now())));
            if !roll.is_moving() {
                self.roll = None;
            }
        }
        if self.roll.is_some() || self.mark.is_moving() || self.turn.is_moving() {
            window.request_animation_frame();
        }
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.move_on(window);
        let (c, side) = (colors(cx), self.turn.now());
        let head = (self.step != Step::Title).then(|| self.head(&c, cx));
        let body = self.body(&c, cx).relative().left(px(side * SLIDE)).opacity(1. - side.abs());
        div()
            .key_context(PLACE)
            .track_focus(&self.board)
            .on_action(cx.listener(|form, _: &Forth, window, cx| form.tab(1, window, cx)))
            .on_action(cx.listener(|form, _: &Back, window, cx| form.tab(-1, window, cx)))
            .flex()
            .flex_col()
            .overflow_x_hidden()
            .capture_action(cx.listener(|form, _: &IndentInline, window, cx| {
                form.tab(1, window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|form, _: &OutdentInline, window, cx| {
                form.tab(-1, window, cx);
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(Self::key))
            .children(head)
            .child(body)
            .child(self.foot(&c, cx))
    }
}
