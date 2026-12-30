use super::settings::SYNC;
use super::widgets::{icon, logo, small_icon, tip};
use super::window::Main;
use crate::link::{Sign, link};
use crate::saved::Look;
use crate::shelf::shelf;
use crate::theme::{self, Colors, colors};
use gpui::{Context, Div, FontWeight, Stateful, Window, WindowControlArea, div, prelude::*, px};
use vibetasks_lang::t;

struct Bar;

impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn control(name: &'static str, area: WindowControlArea, c: &Colors) -> Stateful<Div> {
    let closes = matches!(area, WindowControlArea::Close);
    let hover = if closes { gpui::rgb(0xc42b1c) } else { c.hover };
    div()
        .id(name)
        .w(px(46.))
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |style| style.bg(hover))
        .child(icon(name, 15., c.mid))
}

impl Main {
    pub(super) fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let drag = || div().h_full().flex().items_center().window_control_area(WindowControlArea::Drag);
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .child(drag().pl(px(16.)).pr(px(10.)).child(logo(20., cx)))
            .child(
                small_icon("side", "side", &c)
                    .tooltip(tip(t("Show or hide the sidebar"), t("Ctrl B")))
                    .on_click(cx.listener(|_, _, _, cx| shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side ^= true)))),
            )
            .child(drag().flex_1().min_w(px(40.)).pl(px(8.)).text_size(px(13.)).font_weight(FontWeight::MEDIUM).child("VibeTasks"))
            .children(self.update_chip(&c, cx))
            .children(self.cloud(&c, cx))
            .child(small_icon("look", if c.dark { "moon" } else { "sun" }, &c).tooltip(tip(t("Switch between light and dark"), "")).on_click(
                cx.listener(|_, _, window, cx| {
                    let look = if colors(cx).dark { Look::Light } else { Look::Dark };
                    shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.look = look));
                    theme::apply(window, cx);
                }),
            ))
            .child(
                small_icon("settings", "gear", &c)
                    .mr(px(6.))
                    .tooltip(tip(t("Settings"), t("Ctrl ,")))
                    .on_click(cx.listener(|main, _, window, cx| main.settings(0, window, cx))),
            )
            .child(control("min", WindowControlArea::Min, &c))
            .child(control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, &c))
            .child(control("x", WindowControlArea::Close, &c))
    }

    fn cloud(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (sign, text) = link(cx).read(cx).sign(cx)?;
        let name = match sign {
            Sign::Fine => "cloud-check",
            Sign::Busy => "cloud",
            Sign::Offline => "cloud-off",
            Sign::Bad => "cloud-alert",
        };
        let mark = div().absolute().top(px(3.)).right(px(3.)).size(px(7.)).rounded_full().bg(c.danger);
        let button = small_icon("cloud", name, c).relative().tooltip(tip(text, "")).when(sign == Sign::Bad, |button| button.child(mark));
        Some(button.on_click(cx.listener(|main, _, window, cx| main.settings(SYNC, window, cx))))
    }

    pub(super) fn grip(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        struct Pull;
        let line = colors(cx).main;
        div()
            .id("grip")
            .w(px(8.))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .group("grip")
            .child(div().w(px(2.)).h_full().rounded_full().group_hover("grip", move |style| style.bg(line)))
            .on_drag(Pull, |_, _, _, cx| cx.new(|_| Bar))
            .on_drag_move(cx.listener(|_, event: &gpui::DragMoveEvent<Pull>, _, cx| {
                let wide = event.event.position.x.as_f32().clamp(190., 400.);
                shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side_width = wide));
            }))
    }
}
