use super::detail::Detail;
use super::widgets::{block, chip};
use crate::data::data;
use crate::days::told;
use crate::theme::{Colors, hue};
use gpui::{Context, Div, FontWeight, div, prelude::*, px};
use vibetasks_core::model::{Kind, List, Task};
use vibetasks_lang::{t, tf};

impl Detail {
    pub(super) fn locked(&self, task: &Task, list: &List, c: &Colors, cx: &Context<Self>) -> Div {
        let subject = task.subject.and_then(|id| data(cx).read(cx).book.subject(id));
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(subject.map(|subject| chip(subject.name.clone(), hue(&subject.color, c), c)))
            .when(task.kind == Kind::Exam, |line| line.child(chip(t("Exam"), c.danger.into(), c)));
        div()
            .flex()
            .flex_col()
            .gap(px(17.))
            .child(div().text_size(px(17.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(task.title.clone()))
            .child(chips)
            .when(!task.note.is_empty(), |body| body.child(block(t("Notes"), c).child(task.note.clone())))
            .child(block(t("Due"), c).child(task.due.map_or_else(|| t("No date").to_string(), told)))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(c.low)
                    .child(tf("From {}. You can read this list and tick off its tasks for yourself.", &[&list.name])),
            )
    }
}
