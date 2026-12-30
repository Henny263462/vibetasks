use super::widgets::{card, icon, link, main_button, quiet_button};
use super::window::{Editor, Main};
use crate::theme::Colors;
use gpui::{AnyElement, App, Context, Div, FontWeight, Pixels, Point, SharedString, Stateful, Task, Window, anchored, deferred, div, prelude::*, px};
use std::rc::Rc;
use std::time::Duration;
use vibetasks_lang::t;

pub type Act = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub struct Row {
    pub icon: &'static str,
    pub title: String,
    pub on: bool,
    pub bad: bool,
    pub act: Act,
}

pub struct Menu {
    pub at: Point<Pixels>,
    pub rows: Vec<Row>,
}

pub struct Question {
    pub title: String,
    pub text: String,
    pub yes: String,
    pub act: Act,
}

pub struct Toast {
    text: SharedString,
    bad: bool,
    _fade: Task<()>,
}

impl Row {
    pub fn new(icon: &'static str, title: impl Into<String>, act: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self { icon, title: title.into(), on: false, bad: false, act: Rc::new(act) }
    }

    pub fn on(self, on: bool) -> Self {
        Self { on, ..self }
    }

    pub fn bad(self) -> Self {
        Self { bad: true, ..self }
    }
}

impl Main {
    pub fn say(&mut self, text: impl Into<SharedString>, bad: bool, cx: &mut Context<Self>) {
        let fade = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(if bad { 8 } else { 6 })).await;
            let _ = this.update(cx, |main: &mut Self, cx| {
                main.toast = None;
                cx.notify();
            });
        });
        if bad {
            self.undo = None;
        }
        self.toast = Some(Toast { text: text.into(), bad, _fade: fade });
        cx.notify();
    }

    fn menu_row(&self, index: usize, row: &Row, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (act, hover) = (row.act.clone(), c.hover);
        let color = if row.bad { c.danger } else { c.text };
        div()
            .id(("menu-row", index))
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_color(color)
            .hover(move |style| style.bg(hover))
            .child(icon(row.icon, 15., if row.bad { c.danger } else { c.low }))
            .child(div().flex_1().min_w_0().truncate().child(row.title.clone()))
            .when(row.on, |line| line.child(icon("check", 14., c.accent)))
            .on_click(cx.listener(move |main, _, window, cx| {
                main.menu = None;
                let act = act.clone();
                window.defer(cx, move |window, cx| act(window, cx));
                cx.notify();
            }))
    }

    fn draw_menu(&self, menu: &Menu, c: &Colors, cx: &mut Context<Self>) -> Div {
        let rows: Vec<_> = menu.rows.iter().enumerate().map(|(index, row)| self.menu_row(index, row, c, cx)).collect();
        let list = card(c)
            .id("menu")
            .occlude()
            .p(px(5.))
            .w(px(250.))
            .max_h(px(520.))
            .overflow_y_scroll()
            .text_size(px(13.))
            .children(rows)
            .on_mouse_down_out(cx.listener(|main, _, _, cx| {
                main.menu = None;
                cx.notify();
            }));
        div().child(anchored().position(menu.at).snap_to_window_with_margin(px(8.)).child(list))
    }

    fn draw_question(&self, question: &Question, c: &Colors, cx: &mut Context<Self>) -> Div {
        card(c)
            .w(px(400.))
            .p(px(22.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(question.title.clone()))
            .child(div().text_size(px(13.5)).text_color(c.mid).child(question.text.clone()))
            .child(
                div()
                    .pt(px(12.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(quiet_button("no", t("Cancel"), c).on_click(cx.listener(|main, _, _, cx| {
                        main.question = None;
                        cx.notify();
                    })))
                    .child(main_button("yes", question.yes.clone(), c).on_click(cx.listener(|main, _, window, cx| main.agree(window, cx)))),
            )
    }

    pub(super) fn agree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(question) = self.question.take() {
            window.defer(cx, move |window, cx| (question.act)(window, cx));
        }
        cx.notify();
    }

    pub(super) fn covers(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let shade = |id: &'static str| {
            let shade = div().id(id).absolute().size_full().occlude().bg(gpui::black().opacity(if c.dark { 0.45 } else { 0.25 }));
            shade.p(px(12.)).flex().items_center().justify_center()
        };
        let editor = self.editor.as_ref().map(|editor| match editor {
            Editor::Subject(edit) => self.draw_subject(edit, c, cx).into_any_element(),
            Editor::Lesson(edit) => self.draw_lesson(edit, c, cx).into_any_element(),
            Editor::Share(share) => share.clone().into_any_element(),
            Editor::Enlist(enlist) => enlist.clone().into_any_element(),
        });
        out.extend(editor.map(|editor| deferred(shade("desk").child(editor)).with_priority(1).into_any_element()));
        if let Some(question) = &self.question {
            out.push(deferred(shade("shade").child(self.draw_question(question, c, cx))).with_priority(2).into_any_element());
        }
        if let Some(menu) = &self.menu {
            out.push(deferred(self.draw_menu(menu, c, cx)).with_priority(3).into_any_element());
        }
        if let Some(Toast { text, bad, .. }) = &self.toast {
            let toast = card(c)
                .max_w(px(560.))
                .px(px(14.))
                .py(px(9.))
                .flex()
                .gap(px(9.))
                .items_center()
                .text_size(px(13.))
                .child(icon(if *bad { "warn" } else { "check" }, 16., if *bad { c.danger } else { c.accent }))
                .child(div().min_w_0().child(text.clone()))
                .when(self.undo.is_some(), |toast| {
                    let back = link("undo", t("Undo"), c).pl(px(4.)).text_color(c.accent).font_weight(FontWeight::SEMIBOLD);
                    toast.child(back.on_click(cx.listener(|main, _, _, cx| main.back(cx))))
                });
            let place = div().absolute().left_0().right_0().bottom(px(28.)).flex().justify_center().child(toast);
            out.push(deferred(place).with_priority(4).into_any_element());
        }
        out
    }
}
