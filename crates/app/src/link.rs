use crate::data::{Told, data};
use crate::saved::{folder, is_own};
use crate::why::{trouble, why};
use futures::FutureExt;
use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task};
use std::collections::BTreeMap;
use std::time::Duration;
use vibetasks_core::Id;
use vibetasks_lang::t;
use vibetasks_store::Bond;
use vibetasks_sync::vibesync::{Event, Events, Place, Result, State, Sync, Trouble};
use vibetasks_sync::{BOOK, LIST, Need, open};

const PAUSE: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Fine,
    Busy,
    Offline,
    Bad,
}

pub struct Link {
    pub sync: Option<Sync>,
    pub entry: super::entry::Entry,
    pub need: Need,
    failed: Option<String>,
    troubles: BTreeMap<String, Trouble>,
    is_making: bool,
    is_cut: bool,
    turn: u64,
    soon: Option<Task<()>>,
    _hear: Task<()>,
    _watch: [Subscription; 2],
}

struct Shelf(Entity<Link>);

impl Global for Shelf {}

pub fn link(cx: &App) -> Entity<Link> {
    cx.global::<Shelf>().0.clone()
}

impl Link {
    pub fn install(cx: &mut App) {
        let data = data(cx);
        let entity = cx.new(|cx: &mut Context<Self>| {
            let hear = cx.spawn(async move |this, cx| {
                let opened = cx.background_executor().spawn(async {
                    let vault = (!is_own()).then(|| folder().join("account.bin"));
                    open(&folder().join("sync"), vault.as_deref())
                });
                let events = match opened.await {
                    Ok((sync, events)) => {
                        let _ = this.update(cx, |link, cx| {
                            link.sync = Some(sync);
                            link.trade(cx);
                        });
                        events
                    }
                    Err(error) => {
                        let _ = this.update(cx, |link, cx| link.fail(why(&error), cx));
                        return;
                    }
                };
                Self::listen(this, events, cx).await;
            });
            let watch = [
                cx.observe(&data, |link, data, cx| {
                    if data.read(cx).turn != link.turn {
                        link.later(cx);
                    }
                }),
                cx.on_app_quit(|link, _| {
                    let sync = link.sync.clone();
                    async move { drop(sync.map(|sync| sync.save())) }
                }),
            ];
            Self {
                sync: None,
                entry: Default::default(),
                need: Need::Nothing,
                failed: None,
                troubles: BTreeMap::new(),
                is_making: false,
                is_cut: false,
                turn: 0,
                soon: None,
                _hear: hear,
                _watch: watch,
            }
        });
        cx.set_global(Shelf(entity));
    }

    async fn listen(this: gpui::WeakEntity<Self>, mut events: Events<Event>, cx: &mut gpui::AsyncApp) {
        while let Some(event) = events.recv().await {
            let mut all = vec![event];
            while let Some(Some(event)) = events.recv().now_or_never() {
                all.push(event);
            }
            if this.update(cx, |link, cx| link.heard(all, cx)).is_err() {
                return;
            }
        }
    }

    fn heard(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        if self.sync.as_ref().is_some_and(|sync| sync.state() == State::Live && sync.is_sent()) {
            self.troubles.retain(|_, what| matches!(what, Trouble::Keys | Trouble::Unreadable));
        }
        for event in events {
            match event {
                Event::Trouble { space, what } if self.is_mine(&space) => drop(self.troubles.insert(space, what)),
                Event::State(State::Offline) => self.is_cut = true,
                Event::State(State::Working) => {}
                Event::State(State::Live) => self.is_cut = false,
                Event::State(State::SignedOut) | Event::Account => {
                    self.is_cut = false;
                    self.troubles.clear();
                }
                _ => {}
            }
        }
        self.later(cx);
        cx.notify();
    }

    fn is_mine(&self, space: &str) -> bool {
        self.places().iter().any(|place| place.id == space && [BOOK, LIST].contains(&place.kind.as_str()))
    }

    fn later(&mut self, cx: &mut Context<Self>) {
        if self.soon.is_none() {
            self.soon = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PAUSE).await;
                let _ = this.update(cx, Self::trade);
            }));
        }
    }

    pub fn trade(&mut self, cx: &mut Context<Self>) {
        self.soon = None;
        let Some(sync) = self.sync.clone() else { return };
        let data = data(cx);
        self.turn = data.read(cx).turn;
        match data.update(cx, |data, cx| data.round(&sync, cx)) {
            Ok(report) => (self.need, self.failed) = (report.need, None),
            Err(error) => self.failed = Some(format!("{error:#}")),
        }
        if self.need == Need::Space && !self.is_making {
            self.is_making = true;
            cx.spawn(async move |this, cx| {
                let made = sync.make_space("VibeTasks", BOOK).await;
                let _ = this.update(cx, |link, cx| {
                    link.is_making = false;
                    match made {
                        Ok(_) => link.later(cx),
                        Err(error) => link.fail(why(&error), cx),
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn fail(&mut self, text: String, cx: &mut Context<Self>) {
        self.failed = Some(text);
        cx.notify();
    }

    pub fn settle(&mut self, cx: &mut Context<Self>) {
        let bond = data(cx).read(cx).bond.clone();
        let next = match self.need {
            Need::Stranger => Bond::default(),
            Need::Removed => Bond { book: None, ..bond },
            _ => return,
        };
        if let Err(error) = data(cx).update(cx, |data, _| data.bind(next)) {
            self.failed = Some(format!("{error:#}"));
        }
        self.trade(cx);
    }

    pub fn state(&self) -> State {
        self.sync.as_ref().map_or(State::SignedOut, Sync::state)
    }

    pub fn is_in(&self) -> bool {
        self.state() != State::SignedOut
    }

    pub fn places(&self) -> Vec<Place> {
        self.sync.as_ref().map(Sync::spaces).unwrap_or_default()
    }

    pub fn place(&self, list: Id) -> Option<Place> {
        let id = list.to_string();
        self.places().into_iter().find(|place| place.id == id)
    }

    pub fn invites(&self) -> Vec<Place> {
        self.places().into_iter().filter(|place| place.kind == LIST && !place.accepted).collect()
    }

    pub fn sign(&self, cx: &App) -> Option<(Sign, String)> {
        let sync = self.sync.as_ref();
        let was_in = !data(cx).read(cx).bond.person.is_empty();
        let bad = |text: &str| Some((Sign::Bad, text.to_string()));
        match (self.state(), self.need) {
            (State::SignedOut, _) if was_in && sync.is_some() => {
                return Some((Sign::Offline, t("Signed out. Your tasks are only on this computer.").into()));
            }
            (State::SignedOut, _) => return self.failed.as_deref().filter(|_| was_in).and_then(bad),
            (_, Need::Stranger) => return bad(t("Your tasks belong to another account.")),
            (_, Need::Removed) => return bad(t("Your tasks were deleted from the server.")),
            _ => {}
        }
        if let Some(text) = self.failed.as_deref().or_else(|| self.troubles.values().next().map(|what| trouble(*what))) {
            return bad(text);
        }
        Some(match self.state() {
            State::Live if sync.is_some_and(Sync::is_sent) => (Sign::Fine, t("Everything is up to date").into()),
            State::Offline | State::Working if self.is_cut => (Sign::Offline, t("Offline. Changes are kept and sent later.").into()),
            _ => (Sign::Busy, t("Syncing …").into()),
        })
    }

    pub fn run<T: 'static>(
        &self,
        cx: &mut Context<Self>,
        job: impl Future<Output = Result<T>> + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |link, cx| match done {
                Ok(value) => {
                    then(link, value, cx);
                    link.trade(cx);
                }
                Err(error) => data(cx).update(cx, |_, cx| cx.emit(Told::Bad(why(&error)))),
            });
        })
        .detach();
    }
}
