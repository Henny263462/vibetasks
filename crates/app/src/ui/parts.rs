use super::form::{Form, KINDS, Stop};
use super::widgets::{dot, heading, main_button, pill, small_icon, tip};
use crate::days::{SHORT, month, today};
use crate::theme::{Colors, colors};
use gpui::{Context, Div, FontWeight, Stateful, Window, div, prelude::*, px};
use gpui_component::input::{IndentInline, Input, MoveDown, MoveUp, OutdentInline, Textarea};
use vibetasks_core::Date;
use vibetasks_core::days::{monday, shift};
use vibetasks_core::quick::Found;
use vibetasks_lang::t;

fn cap(keys: &'static str, text: &'static str, c: &Colors) -> Div {
    let key = div().px(px(5.)).rounded(px(5.)).border_1().border_color(c.line).bg(c.panel).text_size(px(11.)).line_height(px(17.)).child(keys);
    div().flex().flex_none().items_center().gap(px(5.)).child(key).child(text)
}

impl Form {
    fn row(&self, stop: Stop, name: &'static str, pills: Vec<Stateful<Div>>, c: &Colors, window: &Window, cx: &Context<Self>) -> Div {
        let handle = self.handle(stop, cx);
        let on = handle.is_focused(window);
        div()
            .flex()
            .p(px(7.))
            .rounded(px(10.))
            .border_1()
            .border_color(if on { c.main.into() } else { gpui::transparent_black() })
            .track_focus(&handle)
            .child(div().w(px(82.)).flex_none().pt(px(6.)).pl(px(3.)).child(heading(name, c)))
            .child(div().flex_1().min_w_0().flex().flex_wrap().gap(px(5.)).children(pills))
    }

    fn days(&self, due: Date, c: &Colors, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let (first, now) = (monday(due), today());
        let turn = |name: &'static str, label: &'static str, by: i32, cx: &mut Context<Self>| {
            let button = small_icon(name, name, c).h(px(42.)).w(px(26.)).tooltip(tip(label, ""));
            button.on_click(cx.listener(move |form, _, _, cx| form.set_day(shift(due, by), cx)))
        };
        let mut all = vec![turn("left", t("Previous week"), -7, cx)];
        all.extend((0..7).map(|by| {
            let (day, hover) = (shift(first, by), c.hover);
            let on = day == due;
            div()
                .id(("day", by as usize))
                .w(px(50.))
                .h(px(42.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .line_height(px(17.))
                .cursor_pointer()
                .when(on, |cell| cell.bg(c.main).text_color(c.on_main))
                .when(!on, |cell| cell.hover(move |style| style.bg(hover)).text_color(if day == now { c.accent } else { c.text }))
                .child(div().text_size(px(11.)).child(t(SHORT[by as usize])))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(day.day().to_string()))
                .on_click(cx.listener(move |form, _, _, cx| form.set_day(day, cx)))
        }));
        all.push(turn("right", t("Next week"), 7, cx));
        all
    }

    fn choices(&self, found: &Found, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Div {
        let subjects = self.subjects(found, c, cx).into_iter().enumerate().map(|(at, (pick, name, color))| {
            let on = pick == found.subject;
            let label = pill(("subject", at), "", on, c).child(dot(8., color)).child(name);
            label.on_click(cx.listener(move |form, _, _, cx| form.set_subject(pick, cx)))
        });
        let subjects = subjects.collect();
        let (dues, at) = self.dues(found, cx);
        let day = found.due.filter(|_| at == dues.len() - 1);
        let dues = dues.into_iter().enumerate().map(|(place, (name, when))| {
            pill(("due", place), name, place == at, c).on_click(cx.listener(move |form, _, _, cx| form.set_due(when, cx)))
        });
        let dues = dues.collect();
        let kinds =
            KINDS.map(|(name, kind)| pill(name, t(name), kind == found.kind, c).on_click(cx.listener(move |form, _, _, cx| form.set_kind(kind, cx))));
        let lists = self.lists(cx);
        let lists = (lists.len() > 1).then(|| {
            let pills = lists.into_iter().enumerate().map(|(at, (id, name))| {
                pill(("list", at), name, id == self.list, c).on_click(cx.listener(move |form, _, _, cx| {
                    form.list = id;
                    cx.notify();
                }))
            });
            pills.collect::<Vec<_>>()
        });
        let days = day.map(|day| (month(day), self.days(day, c, cx)));
        div()
            .flex()
            .flex_col()
            .child(self.row(Stop::Subject, t("Subject"), subjects, c, window, cx))
            .child(self.row(Stop::Due, t("Due"), dues, c, window, cx))
            .children(days.map(|(name, days)| self.row(Stop::Day, name, days, c, window, cx)))
            .child(self.row(Stop::Kind, t("Type"), kinds.into(), c, window, cx))
            .children(lists.map(|lists| self.row(Stop::List, t("List"), lists, c, window, cx)))
    }

    fn foot(&self, ready: bool, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Div {
        let handle = self.handle(Stop::Save, cx);
        let on = handle.is_focused(window);
        let save = main_button("save", t("Save"), c)
            .h(px(32.))
            .rounded(px(8.))
            .when(!ready, |button| button.opacity(0.5))
            .on_click(cx.listener(|form, _, window, cx| form.save(window, cx)));
        let ring = div().p(px(2.)).rounded(px(11.)).border_1().border_color(if on { c.main.into() } else { gpui::transparent_black() });
        div()
            .pt(px(10.))
            .flex()
            .items_center()
            .gap(px(13.))
            .text_size(px(12.))
            .text_color(c.low)
            .child(cap("Tab", t("Next"), c))
            .child(cap("← →", t("Choose"), c))
            .child(cap("Enter", t("Save"), c))
            .child(cap("Esc", t("Close"), c))
            .child(div().flex_1())
            .child(ring.track_focus(&handle).child(save))
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let found = self.found(cx);
        let ready = !self.title.read(cx).value().trim().is_empty();
        let edge = |stop, cx: &Context<Self>| if self.handle(stop, cx).is_focused(window) { c.main } else { c.line };
        let plate = || div().rounded(px(11.)).border_1().bg(c.panel);
        let title = plate().h(px(46.)).px(px(4.)).flex().items_center().border_color(edge(Stop::Title, cx)).text_size(px(16.));
        let title = title.child(Input::new(&self.title).appearance(false).bordered(false).focus_bordered(false).text_size(px(16.)));
        let note = plate().h(px(74.)).p(px(3.)).border_color(edge(Stop::Note, cx)).text_size(px(13.5));
        let note = note.child(Textarea::new(&self.note).appearance(false).bordered(false).h(gpui::relative(1.)));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .capture_action(cx.listener(|_, _: &IndentInline, window, cx| {
                window.focus_next(cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|_, _: &OutdentInline, window, cx| {
                window.focus_prev(cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|form, _: &MoveUp, window, cx| form.subject_by(-1, window, cx)))
            .capture_action(cx.listener(|form, _: &MoveDown, window, cx| form.subject_by(1, window, cx)))
            .on_key_down(cx.listener(Self::key))
            .child(title)
            .child(self.choices(&found, &c, window, cx))
            .child(note)
            .child(self.foot(ready, &c, window, cx))
    }
}
