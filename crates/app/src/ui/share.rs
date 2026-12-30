use super::window::{Editor, Main};
use crate::link::link;
use crate::why::why;
use gpui::{ClipboardItem, Context, Entity, Subscription, WeakEntity, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::Id;
use vibetasks_lang::t;
use vibetasks_sync::vibesync::{Error, Fault, Member, Result, Role, Shared, Sync};

pub(super) const USES: u32 = 30;
pub(super) const DAYS: u32 = 7;

pub struct Share {
    pub(super) list: Id,
    pub(super) name: Entity<InputState>,
    pub(super) email: Entity<InputState>,
    pub(super) role: Role,
    pub(super) members: Vec<Member>,
    pub(super) links: Vec<Shared>,
    pub(super) made: Option<String>,
    pub(super) copied: bool,
    pub(super) busy: bool,
    pub(super) note: Option<String>,
    pub(super) main: WeakEntity<Main>,
    count: u32,
    _watch: [Subscription; 3],
}

impl Share {
    fn new(list: Id, main: WeakEntity<Main>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let own = link(cx);
        let place = own.read(cx).place(list);
        let count = place.as_ref().map_or(0, |place| place.members);
        let name = cx.new(|cx| InputState::new(window, cx).default_value(place.map(|place| place.name).unwrap_or_default()));
        let email = cx.new(|cx| InputState::new(window, cx).placeholder(t("E-mail address of an account")));
        let watch = [
            cx.subscribe(&name, |share, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    share.rename(cx);
                }
            }),
            cx.subscribe_in(&email, window, |share, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => share.invite(window, cx),
                _ => cx.notify(),
            }),
            cx.observe(&own, |share, own, cx| {
                let count = own.read(cx).place(share.list).map_or(0, |place| place.members);
                if count != share.count {
                    share.count = count;
                    share.load(cx);
                }
                cx.notify();
            }),
        ];
        let share = Self {
            list,
            name,
            email,
            role: Role::Editor,
            members: Vec::new(),
            links: Vec::new(),
            made: None,
            copied: false,
            busy: false,
            note: None,
            main,
            count,
            _watch: watch,
        };
        share.load(cx);
        share
    }

    pub(super) fn owns(&self, cx: &Context<Self>) -> bool {
        link(cx).read(cx).place(self.list).is_some_and(|place| place.role == Role::Owner)
    }

    fn load(&self, cx: &mut Context<Self>) {
        let (Some(sync), space, owns) = (link(cx).read(cx).sync.clone(), self.list.to_string(), self.owns(cx)) else { return };
        cx.spawn(async move |this, cx| {
            let members = sync.members(&space).await;
            let links = if owns { sync.links(&space).await.unwrap_or_default() } else { Vec::new() };
            let _ = this.update(cx, |share, cx| {
                match members {
                    Ok(members) => (share.members, share.links) = (members, links),
                    Err(error) => share.note = Some(why(&error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn work<T: 'static, F: Future<Output = Result<T>> + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        job: impl FnOnce(Sync, String) -> F,
        then: impl FnOnce(&mut Self, T) + 'static,
    ) {
        let Some(sync) = link(cx).read(cx).sync.clone().filter(|_| !self.busy) else { return };
        (self.busy, self.note) = (true, None);
        let job = job(sync, self.list.to_string());
        cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |share, cx| {
                share.busy = false;
                match done {
                    Ok(value) => then(share, value),
                    Err(Error::Refused(Fault::Taken, _)) => share.note = Some(t("This person is already in the list.").into()),
                    Err(error) => share.note = Some(why(&error)),
                }
                share.load(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let (name, owns) = (self.name.read(cx).value().trim().to_string(), self.owns(cx));
        let old = link(cx).read(cx).place(self.list).map(|place| place.name);
        if owns && !name.is_empty() && old.as_ref() != Some(&name) {
            self.work(cx, |sync, space| async move { sync.rename_space(&space, &name).await }, |_, ()| ());
        }
    }

    pub(super) fn invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (email, role) = (self.email.read(cx).value().trim().to_string(), self.role);
        if email.is_empty() || self.busy {
            return;
        }
        self.email.update(cx, |state, cx| state.set_value("", window, cx));
        let job = |sync: Sync, space: String| async move {
            let person = match sync.find_person(&email).await {
                Err(Error::Refused(Fault::Missing, _)) => return Ok(Some(email)),
                other => other?,
            };
            sync.add_member(&space, &person, role).await.map(|()| None)
        };
        self.work(cx, job, |share, missing| {
            share.note = missing.map(|email| vibetasks_lang::tf("{} has no account on this server. Send a link instead.", &[&email]));
        });
    }

    pub(super) fn make_link(&mut self, cx: &mut Context<Self>) {
        let role = self.role;
        self.work(
            cx,
            |sync, space| async move { sync.share_link(&space, role, USES, DAYS).await },
            |share, made| (share.made, share.copied) = (Some(made), false),
        );
    }

    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(made) = self.made.clone() {
            cx.write_to_clipboard(ClipboardItem::new_string(made));
            self.copied = true;
            cx.notify();
        }
    }

    pub(super) fn cut_link(&mut self, id: String, cx: &mut Context<Self>) {
        self.made = None;
        self.work(cx, |sync, space| async move { sync.cut_link(&space, &id).await }, |_, ()| ());
    }

    pub(super) fn set_role(&mut self, user: i64, role: Role, cx: &mut Context<Self>) {
        self.work(cx, |sync, space| async move { sync.set_role(&space, user, role).await }, |_, ()| ());
    }

    pub(super) fn remove(&mut self, user: i64, cx: &mut Context<Self>) {
        self.work(cx, |sync, space| async move { sync.remove_member(&space, user).await }, |_, ()| ());
    }
}

impl Main {
    #[cfg(feature = "drive")]
    pub fn made_link(&self, cx: &gpui::App) -> String {
        let Some(Editor::Share(share)) = &self.editor else { return String::new() };
        share.read(cx).made.clone().unwrap_or_default()
    }

    pub(super) fn share(&mut self, list: Id, window: &mut Window, cx: &mut Context<Self>) {
        let main = cx.weak_entity();
        self.editor = Some(Editor::Share(cx.new(|cx| Share::new(list, main, window, cx))));
        self.menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
}
