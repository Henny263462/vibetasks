use super::settings::Settings;
use super::window::Main;
use gpui::{AnyWindowHandle, Bounds, Context, Entity, TitlebarOptions, Window, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_component::Root;
use vibetasks_lang::t;

pub struct Desk {
    view: Entity<Settings>,
    window: Option<AnyWindowHandle>,
}

impl Main {
    pub fn settings(&mut self, part: usize, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(desk) = &self.desk {
            desk.view.update(cx, |view, cx| {
                view.part = part;
                cx.notify();
            });
            if let Some(handle) = desk.window {
                let _ = handle.update(cx, |_, window, _| window.activate_window());
            }
            return;
        }
        let main = cx.weak_entity();
        let view = cx.new(|cx| Settings::new(part, main, cx));
        self.desk = Some(Desk { view: view.clone(), window: None });
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(900.), px(660.)), cx))),
            window_min_size: Some(size(px(720.), px(420.))),
            titlebar: Some(TitlebarOptions { title: Some(t("Settings").into()), appears_transparent: true, traffic_light_position: None }),
            show: std::env::var_os("VIBETASKS_DRIVE").is_none(),
            ..Default::default()
        };
        let main = cx.weak_entity();
        let opened = cx.open_window(options, move |window, cx| {
            window.focus(&view.read(cx).focus.clone(), cx);
            window.on_window_should_close(cx, move |_, cx| {
                let _ = main.update(cx, |main, _| main.desk = None);
                true
            });
            cx.new(|cx| Root::new(view, window, cx))
        });
        cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |main, cx| match opened {
                Ok(handle) => {
                    if let Some(desk) = &mut main.desk {
                        desk.window = Some(handle.into());
                    }
                }
                Err(error) => {
                    main.desk = None;
                    main.say(format!("{error:#}"), true, cx);
                }
            });
        })
        .detach();
    }

    #[cfg(feature = "drive")]
    pub fn desk_window(&self) -> Option<AnyWindowHandle> {
        self.desk.as_ref()?.window
    }

    pub fn shut_desk(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.desk.take().and_then(|desk| desk.window) {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }
}
