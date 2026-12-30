use super::widgets::{chip, icon, main_button};
use super::window::Only;
use crate::data::data;
use crate::days::{exact, told};
use crate::theme::{Colors, colors, hue};
use gpui::{Context, Div, Entity, EventEmitter, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use vibetasks_core::model::Kind;
use vibetasks_core::quick::{Found, Pick, Wish};
use vibetasks_core::{Date, Id};
use vibetasks_lang::{t, tf};

pub struct Quick {
    pub input: Entity<InputState>,
    day: Option<Date>,
    only: Option<Only>,
    _watch: [Subscription; 2],
}

pub struct Added;

impl EventEmitter<Added> for Quick {}

impl Quick {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t("New task, for example: Math p. 42 by Friday")));
        let watch = [
            cx.subscribe_in(&input, window, |quick, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => quick.add(window, cx),
                _ => cx.notify(),
            }),
            cx.observe(&data(cx), |_, _, cx| cx.notify()),
        ];
        Self { input, day: None, only: None, _watch: watch }
    }

    pub fn aim(&mut self, day: Option<Date>, only: Option<Only>, cx: &mut Context<Self>) {
        if (self.day, self.only) != (day, only) {
            (self.day, self.only) = (day, only);
            cx.notify();
        }
    }

    fn list(&self) -> Option<Id> {
        if let Some(Only::List(id)) = self.only { Some(id) } else { None }
    }

    fn found(&self, cx: &Context<Self>) -> Option<Found> {
        let text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return None;
        }
        let data = data(cx).read(cx);
        let mut found = data.read(&text, Wish::default());
        if let (None, Some(Only::Subject(id))) = (found.subject, self.only) {
            found.subject = Some(Pick::Own(id));
            if found.due.is_none() && found.kind == Kind::Task {
                found.due = data.next(Some(id));
                found.guessed = found.due.is_some();
            }
        }
        if let (Some(day), true) = (self.day, found.due.is_none() || found.guessed) {
            (found.due, found.guessed) = (Some(day), false);
        }
        Some(found)
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.found(cx) else { return };
        let list = self.list();
        if !data(cx).update(cx, |data, cx| data.add(found, String::new(), list, cx)) {
            return;
        }
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        cx.emit(Added);
        cx.notify();
    }

    fn signs(&self, found: &Found, c: &Colors, cx: &Context<Self>) -> Div {
        let book = &data(cx).read(cx).book;
        let subject = found.subject.map(|pick| match pick {
            Pick::Own(id) => book.subject(id).map_or((String::new(), String::new()), |subject| (subject.name.clone(), subject.color.clone())),
            Pick::New(known) => (tf("{} (new)", &[&t(known.name)]), known.color.into()),
        });
        let list = self.list().and_then(|id| book.list(id));
        let due = found.due.map(|due| match found.guessed {
            true => tf("{}, next lesson", &[&exact(due)]),
            false => told(due),
        });
        let line = |name: &str, text: String| {
            div().flex().flex_none().items_center().gap(px(5.)).text_color(c.mid).child(icon(name, 13., c.low)).child(text)
        };
        div()
            .pt(px(7.))
            .px(px(4.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .text_size(px(12.5))
            .children(subject.map(|(name, color)| chip(name, hue(&color, c), c)))
            .when(found.kind == Kind::Exam, |line| line.child(chip(t("Exam"), c.danger.into(), c)))
            .children(list.map(|list| line("users", list.name.clone())))
            .child(line("calendar", due.unwrap_or_else(|| t("No date").into())))
            .child(div().min_w_0().truncate().text_color(c.low).child(found.title.clone()))
    }
}

impl Render for Quick {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let found = self.found(cx);
        let line = div()
            .h(px(44.))
            .pl(px(13.))
            .pr(px(6.))
            .flex()
            .items_center()
            .rounded(px(11.))
            .border_1()
            .border_color(if found.is_some() { c.main } else { c.line })
            .bg(c.panel)
            .text_size(px(14.5))
            .child(icon("plus", 17., c.main))
            .child(Input::new(&self.input).appearance(false).bordered(false).focus_bordered(false))
            .when(found.is_some(), |line| {
                let add = main_button("quick-add", t("Add"), &c).h(px(31.)).px(px(13.)).rounded(px(8.));
                line.child(add.on_click(cx.listener(|quick, _, window, cx| quick.add(window, cx))))
            });
        div().child(line).children(found.map(|found| self.signs(&found, &c, cx)))
    }
}
