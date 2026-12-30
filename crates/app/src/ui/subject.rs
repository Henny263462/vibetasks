use super::widgets::{block, card, field, link, main_button, pill, quiet_button, small_icon};
use super::window::{Editor, Main};
use crate::data::data;
use crate::theme::{Colors, hue};
use gpui::{Context, Div, Entity, FontWeight, Stateful, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::Id;
use vibetasks_core::model::Subject;
use vibetasks_core::subjects::{COLORS, SUBJECTS, color, of};
use vibetasks_lang::t;
use vibetasks_store::book::Change;

pub struct SubjectEdit {
    id: Option<Id>,
    name: Entity<InputState>,
    color: String,
    painted: bool,
    _watch: Subscription,
}

pub(super) fn head(text: &'static str, c: &Colors, cx: &mut Context<Main>) -> Div {
    div()
        .pb(px(18.))
        .flex()
        .items_center()
        .child(div().flex_1().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(text))
        .child(small_icon("editor-x", "x", c).on_click(cx.listener(|main, _, window, cx| main.shut_editor(window, cx))))
}

impl Main {
    pub(super) fn edit_subject(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let book = &data(cx).read(cx).book;
        let old = id.and_then(|id| book.subject(id)).cloned();
        let painted = old.is_some();
        let count = book.subjects.len();
        let old = old.unwrap_or_else(|| Subject { color: color("", count).into(), ..Subject::default() });
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(t("For example Math")).default_value(old.name));
        let watch = cx.subscribe_in(&name, window, |main, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => main.save_subject(window, cx),
            InputEvent::Change => main.named(cx),
            _ => {}
        });
        name.update(cx, |name, cx| name.focus(window, cx));
        self.editor = Some(Editor::Subject(SubjectEdit { id, name, color: old.color, painted, _watch: watch }));
        self.menu = None;
        cx.notify();
    }

    fn named(&mut self, cx: &mut Context<Self>) {
        if let Some(Editor::Subject(edit)) = &mut self.editor
            && let (false, Some(known)) = (edit.painted, of(&edit.name.read(cx).value()))
        {
            edit.color = known.color.into();
        }
        cx.notify();
    }

    fn save_subject(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Editor::Subject(edit)) = &self.editor else { return };
        let (id, name, color) = (edit.id, edit.name.read(cx).value().trim().to_string(), edit.color.clone());
        if name.is_empty() {
            return self.say(t("Give the subject a name first."), true, cx);
        }
        let same = |subject: &Subject| Some(subject.id) != id && subject.name.to_lowercase() == name.to_lowercase();
        if data(cx).read(cx).book.subjects.iter().any(same) {
            return self.say(t("You already have this subject."), true, cx);
        }
        self.shut_editor(window, cx);
        data(cx).update(cx, |data, cx| {
            let id = id.unwrap_or_else(Id::fresh);
            data.make(vec![Change::Subject(Subject { id, name, color, guest: false })], cx);
        });
    }

    fn paints(&self, edit: &SubjectEdit, c: &Colors, cx: &mut Context<Self>) -> Div {
        let dots = COLORS.iter().map(|color| {
            let fill = hue(color, c);
            div()
                .id(*color)
                .size(px(32.))
                .p(px(3.))
                .rounded_full()
                .border_2()
                .border_color(if edit.color == *color { fill } else { gpui::transparent_black() })
                .cursor_pointer()
                .child(div().size_full().rounded_full().bg(fill))
                .on_click(cx.listener(|main, _, _, cx| {
                    if let Some(Editor::Subject(edit)) = &mut main.editor {
                        (edit.color, edit.painted) = (color.to_string(), true);
                    }
                    cx.notify();
                }))
        });
        block(t("Color"), c).child(div().flex().flex_wrap().gap(px(3.)).children(dots.collect::<Vec<_>>()))
    }

    pub(super) fn draw_subject(&self, edit: &SubjectEdit, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let own = &data(cx).read(cx).book.subjects;
        let left = SUBJECTS.iter().filter(|known| !own.iter().any(|subject| of(&subject.name).is_some_and(|own| own.name == known.name)));
        let left: Vec<_> = left.collect();
        let ideas = left.into_iter().enumerate().map(|(index, known)| {
            pill(("known", index), t(known.name), false, c).on_click(cx.listener(|main, _, window, cx| {
                let Some(Editor::Subject(edit)) = &main.editor else { return };
                let name = edit.name.clone();
                name.update(cx, |name, cx| name.set_value(t(known.name), window, cx));
                main.named(cx);
            }))
        });
        let ideas = div().pt(px(9.)).flex().flex_wrap().gap(px(5.)).children(ideas.collect::<Vec<_>>());
        let new = edit.id.is_none();
        let gone = edit.id.filter(|id| own.iter().any(|subject| subject.id == *id && !subject.guest)).map(|id| {
            link("subject-gone", t("Delete"), c).text_color(c.danger).on_click(cx.listener(move |main, _, window, cx| {
                main.shut_editor(window, cx);
                main.ask_subject(id, cx);
            }))
        });
        let foot = div()
            .pt(px(22.))
            .flex()
            .items_center()
            .gap(px(8.))
            .children(gone)
            .child(div().flex_1())
            .child(quiet_button("cancel", t("Cancel"), c).on_click(cx.listener(|main, _, window, cx| main.shut_editor(window, cx))))
            .child(main_button("save", t("Save"), c).on_click(cx.listener(|main, _, window, cx| main.save_subject(window, cx))));
        card(c)
            .id("editor")
            .occlude()
            .w(px(480.))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .child(head(if new { t("New subject") } else { t("Edit subject") }, c, cx))
            .child(block(t("Name"), c).child(field(&edit.name, c)).when(new, |block| block.child(ideas)))
            .child(self.paints(edit, c, cx).pt(px(16.)))
            .child(foot)
    }
}
