use crate::shelf::shelf;
use crate::ui::capture;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{AnyWindowHandle, App, AppContext, Context, Entity, Global, Subscription, Task};
use vibetasks_lang::{code, t};
use vibetasks_win::{Call, Hotkey, Labels, Tray, listen};

pub struct Stage {
    pub main: Option<AnyWindowHandle>,
    pub quick: Option<AnyWindowHandle>,
    tray: Option<(Tray, &'static str)>,
    hotkey: Option<Hotkey>,
    tell: UnboundedSender<Call>,
    _hear: Task<()>,
    _watch: Subscription,
}

struct Place(Entity<Stage>);

impl Global for Place {}

pub fn stage(cx: &App) -> Entity<Stage> {
    cx.global::<Place>().0.clone()
}

fn is_hidden() -> bool {
    std::env::var_os("VIBETASKS_DRIVE").is_some()
}

impl Stage {
    pub fn install(cx: &mut App) {
        let (tell, mut hear) = unbounded();
        if !is_hidden() {
            let tell = tell.clone();
            listen(&crate::saved::folder(), move |call| drop(tell.unbounded_send(call)));
        }
        let saved = shelf(cx);
        let entity = cx.new(|cx: &mut Context<Self>| {
            let task = cx.spawn(async move |_, cx| {
                while let Some(call) = hear.next().await {
                    cx.update(|cx| heed(call, cx));
                }
            });
            let watch = cx.observe(&saved, |stage, _, cx| stage.settle(cx));
            Self { main: None, quick: None, tray: None, hotkey: None, tell, _hear: task, _watch: watch }
        });
        entity.update(cx, |stage, cx| stage.settle(cx));
        cx.set_global(Place(entity));
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        if is_hidden() {
            return;
        }
        let saved = &shelf(cx).read(cx).saved;
        if !saved.hotkey {
            self.hotkey = None;
        } else if self.hotkey.is_none() {
            let tell = self.tell.clone();
            self.hotkey = Hotkey::new(b'H', move || drop(tell.unbounded_send(Call::Add)));
        }
        if !saved.background {
            self.tray = None;
        } else if self.tray.as_ref().is_none_or(|(_, spoken)| *spoken != code()) {
            let tell = self.tell.clone();
            self.tray = None;
            let labels = Labels { show: t("Open VibeTasks").into(), add: t("New task").into(), quit: t("Quit").into() };
            self.tray = Tray::new(labels, move |call| drop(tell.unbounded_send(call))).map(|tray| (tray, code()));
        }
    }

    pub fn has_hotkey(&self) -> bool {
        self.hotkey.is_some()
    }
}

pub fn heed(call: Call, cx: &mut App) {
    let place = stage(cx);
    match call {
        Call::Show => {
            let there = place.read(cx).main;
            if there.is_none_or(|main| main.update(cx, |_, window, _| window.activate_window()).is_err()) {
                crate::open(cx);
            }
        }
        Call::Add => {
            let there = place.read(cx).quick;
            if there.is_none_or(|quick| quick.update(cx, |_, window, _| window.activate_window()).is_err()) {
                capture::open(cx);
            }
        }
        Call::Quit => leave(cx),
    }
}

pub fn leave(cx: &mut App) {
    let place = stage(cx);
    let main = place.update(cx, |stage, _| {
        (stage.tray, stage.hotkey) = (None, None);
        stage.main.take()
    });
    if let Some(main) = main {
        let _ = main.update(cx, |_, window, cx| crate::keep(window, cx));
    }
    cx.quit();
}
