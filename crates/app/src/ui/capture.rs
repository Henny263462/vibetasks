use super::quick::{Added, Quick};
use super::widgets::{heading, small_icon};
use crate::stage::stage;
use crate::theme::{self, FONT, colors};
use gpui::{
    App, Bounds, Context, Entity, Focusable, KeyDownEvent, Subscription, TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowKind,
    WindowOptions, div, prelude::*, px, size,
};
use gpui_component::Root;
use vibetasks_lang::t;

struct Capture {
    quick: Entity<Quick>,
    _watch: Subscription,
}

fn shut(window: &mut Window, cx: &mut App) {
    stage(cx).update(cx, |stage, _| stage.quick = None);
    window.remove_window();
}

impl Render for Capture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .border_1()
            .border_color(c.line)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    shut(window, cx);
                }
            }))
            .child(
                div()
                    .h(px(40.))
                    .pl(px(18.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .child(div().flex_1().h_full().flex().items_center().window_control_area(WindowControlArea::Drag).child(heading("VibeTasks", &c)))
                    .child(small_icon("shut", "x", &c).on_click(|_, window, cx| shut(window, cx))),
            )
            .child(div().px(px(16.)).child(self.quick.clone()))
    }
}

pub fn open(cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(600.), px(136.)), cx))),
        titlebar: Some(TitlebarOptions { title: Some(t("New task").into()), appears_transparent: true, traffic_light_position: None }),
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        theme::apply(window, cx);
        let quick = cx.new(|cx| Quick::new(window, cx));
        let handle = window.window_handle();
        stage(cx).update(cx, |stage, _| stage.quick = Some(handle));
        window.on_window_should_close(cx, |_, cx| {
            stage(cx).update(cx, |stage, _| stage.quick = None);
            true
        });
        window.activate_window();
        window.focus(&quick.read(cx).input.focus_handle(cx), cx);
        let view = cx.new(|cx| {
            let watch = cx.subscribe_in(&quick, window, |_, _, _: &Added, window, cx| shut(window, cx));
            Capture { quick, _watch: watch }
        });
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}
