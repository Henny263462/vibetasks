use super::form::{Form, Stop};
use super::quick::{Added, Quick};
use super::widgets::{heading, small_icon};
use crate::shelf::shelf;
use crate::stage::stage;
use crate::theme::{self, FONT, colors};
use gpui::{
    App, Bounds, Context, Entity, Focusable, KeyDownEvent, Pixels, Subscription, TitlebarOptions, Window, WindowBounds, WindowControlArea,
    WindowKind, WindowOptions, div, point, prelude::*, px, size,
};
use gpui_component::Root;
use gpui_component::input::IndentInline;
use vibetasks_lang::t;

const WIDE: Pixels = px(600.);
const SHORT: Pixels = px(136.);
const LONG: Pixels = px(500.);

enum Field {
    Short(Entity<Quick>),
    Long(Entity<Form>),
}

struct Capture {
    field: Field,
    high: Pixels,
    _watch: Subscription,
}

fn shut(window: &mut Window, cx: &mut App) {
    stage(cx).update(cx, |stage, _| stage.quick = None);
    window.remove_window();
}

impl Capture {
    fn new(options: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if options {
            let (field, watch) = Self::long(String::new(), Stop::Title, window, cx);
            return Self { field, high: LONG, _watch: watch };
        }
        let quick = cx.new(|cx| Quick::new(window, cx));
        window.focus(&quick.read(cx).input.focus_handle(cx), cx);
        let watch = cx.subscribe_in(&quick, window, |_, _, _: &Added, window, cx| shut(window, cx));
        Self { field: Field::Short(quick), high: SHORT, _watch: watch }
    }

    fn long(text: String, stop: Stop, window: &mut Window, cx: &mut Context<Self>) -> (Field, Subscription) {
        let form = cx.new(|cx| Form::new(text, window, cx));
        form.update(cx, |form, cx| form.go(stop, window, cx));
        let watch = cx.subscribe_in(&form, window, |_, _, _: &Added, window, cx| shut(window, cx));
        (Field::Long(form), watch)
    }

    fn unfold(&mut self, _: &IndentInline, window: &mut Window, cx: &mut Context<Self>) {
        let Field::Short(quick) = &self.field else { return };
        let text = quick.read(cx).input.read(cx).value().to_string();
        (self.field, self._watch) = Self::long(text, Stop::Subject, window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    fn fit(&mut self, high: Pixels, window: &mut Window, cx: &App) {
        let room = window.display(cx).map_or(high, |display| display.visible_bounds().size.height - px(40.));
        let high = high.ceil().min(room);
        if matches!(self.field, Field::Long(_)) && high != self.high {
            self.high = high;
            window.resize(size(WIDE, high));
        }
    }
}

impl Render for Capture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let this = cx.weak_entity();
        let head = div()
            .h(px(40.))
            .pl(px(18.))
            .pr(px(8.))
            .flex()
            .items_center()
            .child(div().flex_1().h_full().flex().items_center().window_control_area(WindowControlArea::Drag).child(heading("VibeTasks", &c)))
            .child(small_icon("shut", "x", &c).on_click(|_, window, cx| shut(window, cx)));
        let body = div().px(px(16.)).pb(px(14.)).map(|body| match &self.field {
            Field::Short(quick) if quick.read(cx).input.read(cx).value().is_empty() => {
                let hint = div().pt(px(8.)).pl(px(4.)).text_size(px(12.5)).text_color(c.low);
                body.child(quick.clone()).child(hint.child(t("Tab for subject, date and notes")))
            }
            Field::Short(quick) => body.child(quick.clone()),
            Field::Long(form) => body.child(form.clone()),
        });
        div()
            .id("capture")
            .size_full()
            .overflow_y_scroll()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .border_1()
            .border_color(c.line)
            .capture_action(cx.listener(Self::unfold))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    shut(window, cx);
                }
            }))
            .child(
                div()
                    .on_children_prepainted(move |parts, window, cx| {
                        let high = parts.iter().map(|part| part.size.height).sum::<Pixels>() + px(2.);
                        let _ = this.update(cx, |capture, cx| capture.fit(high, window, cx));
                    })
                    .child(head)
                    .child(body),
            )
    }
}

fn place(high: Pixels, cx: &App) -> Bounds<Pixels> {
    let room = cx.primary_display().map(|display| display.visible_bounds()).unwrap_or_default();
    let top = ((room.size.height - LONG) / 2.).max(px(20.));
    Bounds::new(room.origin + point((room.size.width - WIDE) / 2., top), size(WIDE, high))
}

pub fn open(cx: &mut App) {
    let options = shelf(cx).read(cx).saved.options;
    let hidden = std::env::var_os("VIBETASKS_DRIVE").is_some();
    let bounds = place(if options { LONG } else { SHORT }, cx);
    let window = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(t("New task").into()), appears_transparent: true, traffic_light_position: None }),
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        show: !hidden,
        focus: !hidden,
        ..Default::default()
    };
    let opened = cx.open_window(window, move |window, cx| {
        theme::apply(window, cx);
        let handle = window.window_handle();
        stage(cx).update(cx, |stage, _| stage.quick = Some(handle));
        window.on_window_should_close(cx, |_, cx| {
            stage(cx).update(cx, |stage, _| stage.quick = None);
            true
        });
        if !hidden {
            window.activate_window();
        }
        let view = cx.new(|cx| Capture::new(options, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}
