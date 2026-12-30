use super::widgets::{block, card, field, main_button, quiet_button, small_icon};
use super::window::{Editor, Main};
use crate::link::link;
use crate::theme::colors;
use crate::why::why;
use gpui::{Context, Entity, FontWeight, Subscription, WeakEntity, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::Id;
use vibetasks_lang::t;
use vibetasks_sync::LIST;
use vibetasks_sync::vibesync::{Error, Fault, Result, Sync};

pub struct Enlist {
    joins: bool,
    text: Entity<InputState>,
    busy: bool,
    note: Option<String>,
    main: WeakEntity<Main>,
    _watch: Subscription,
}

async fn join(sync: Sync, text: String) -> Result<Option<String>> {
    if sync.look_at_link(&text).await?.kind != LIST {
        return Ok(None);
    }
    sync.join(&text).await.map(Some)
}

impl Enlist {
    fn new(joins: bool, main: WeakEntity<Main>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = if joins { t("Paste the link here") } else { t("For example Homework 9b") };
        let text = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        text.update(cx, |text, cx| text.focus(window, cx));
        let watch = cx.subscribe_in(&text, window, |enlist, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                enlist.go(window, cx);
            }
        });
        Self { joins, text, busy: false, note: None, main, _watch: watch }
    }

    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().trim().to_string();
        let Some(sync) = link(cx).read(cx).sync.clone().filter(|_| !self.busy && !text.is_empty()) else { return };
        (self.busy, self.note) = (true, None);
        let joins = self.joins;
        cx.spawn_in(window, async move |this, cx| {
            let done = if joins { join(sync, text).await } else { sync.make_space(&text, LIST).await.map(Some) };
            let _ = this.update_in(cx, |enlist, window, cx| enlist.done(done, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn done(&mut self, done: Result<Option<String>>, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        cx.notify();
        self.note = match done {
            Ok(Some(space)) => {
                let (main, shares) = (self.main.clone(), !self.joins);
                window.defer(cx, move |window, cx| {
                    link(cx).update(cx, |link, cx| link.trade(cx));
                    if let Some(list) = Id::read(&space) {
                        let _ = main.update(cx, |main, cx| main.enlisted(list, shares, window, cx));
                    }
                });
                return;
            }
            Ok(None) => Some(t("This link belongs to another app.").into()),
            Err(Error::Refused(Fault::Missing | Fault::Code, _)) => Some(t("This link is no longer valid.").into()),
            Err(error) => Some(why(&error)),
        };
    }
}

impl Main {
    pub(super) fn enlist(&mut self, joins: bool, window: &mut Window, cx: &mut Context<Self>) {
        let main = cx.weak_entity();
        self.editor = Some(Editor::Enlist(cx.new(|cx| Enlist::new(joins, main, window, cx))));
        self.menu = None;
        cx.notify();
    }
}

impl Render for Enlist {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let (head, label, yes) = match self.joins {
            true => (t("Join a list"), t("Link"), t("Join")),
            false => (t("New shared list"), t("Name"), t("Create")),
        };
        let shut = |main: &WeakEntity<Main>| {
            let main = main.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| drop(main.update(cx, |main, cx| main.shut_editor(window, cx)))
        };
        let head = div()
            .pb(px(18.))
            .flex()
            .items_center()
            .child(div().flex_1().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(head))
            .child(small_icon("editor-x", "x", &c).on_click(shut(&self.main)));
        let go = main_button("go", if self.busy { t("One moment …") } else { yes }, &c).when(self.busy, |button| button.opacity(0.6));
        let foot = div()
            .pt(px(20.))
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(quiet_button("cancel", t("Cancel"), &c).on_click(shut(&self.main)))
            .child(go.on_click(cx.listener(|enlist, _, window, cx| enlist.go(window, cx))));
        card(&c)
            .occlude()
            .w(px(440.))
            .max_w_full()
            .p(px(24.))
            .child(head)
            .child(block(label, &c).child(field(&self.text, &c)))
            .children(self.note.clone().map(|note| div().pt(px(10.)).text_size(px(13.)).text_color(c.danger).child(note)))
            .child(foot)
    }
}
