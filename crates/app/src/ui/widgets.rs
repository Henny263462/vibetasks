use crate::theme::{Colors, colors, ink};
use gpui::{AnyView, App, Context, Div, ElementId, Entity, FontWeight, Hsla, SharedString, Stateful, Svg, Window, div, prelude::*, px, svg};
use gpui_component::input::{Input, InputState};

pub fn icon(name: &str, size: f32, color: impl Into<Hsla>) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none().text_color(color)
}

pub fn logo(size: f32, cx: &App) -> Svg {
    icon("logo", size, colors(cx).main)
}

pub fn main_button(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.main_hover;
    plate(id, label).bg(c.main).text_color(c.on_main).hover(move |style| style.bg(hover))
}

pub fn quiet_button(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    plate(id, label).bg(c.panel).border_1().border_color(c.line).text_color(c.text).hover(move |style| style.bg(hover))
}

fn plate(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(38.))
        .px(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(label.into())
}

pub fn small_icon(id: impl Into<ElementId>, name: &str, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    div()
        .id(id)
        .size(px(30.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon(name, 16., c.mid))
}

pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.text;
    div().id(id).text_size(px(13.)).text_color(c.mid).cursor_pointer().hover(move |style| style.text_color(hover)).child(label.into())
}

pub fn choices(c: &Colors) -> Div {
    div().flex().flex_none().p(px(3.)).rounded(px(10.)).bg(c.hover)
}

pub fn choice(label: impl Into<SharedString>, on: bool, c: &Colors) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(label.clone())
        .h(px(30.))
        .px(px(13.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(7.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { c.text } else { c.mid })
        .when(on, |button| button.bg(c.panel).shadow_sm())
        .cursor_pointer()
        .child(label)
}

struct Tip(SharedString, SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        div().pt(px(6.)).child(
            div()
                .flex()
                .gap(px(8.))
                .px(px(9.))
                .py(px(5.))
                .rounded(px(7.))
                .bg(c.panel)
                .border_1()
                .border_color(c.line)
                .shadow_md()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(c.text)
                .child(self.0.clone())
                .when(!self.1.is_empty(), |tip| tip.child(div().text_color(c.low).child(self.1.clone()))),
        )
    }
}

pub fn tip(text: impl Into<SharedString>, keys: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (text, keys) = (text.into(), keys.into());
    move |_, cx| cx.new(|_| Tip(text.clone(), keys.clone())).into()
}

pub fn card(c: &Colors) -> Div {
    div().bg(c.panel).border_1().border_color(c.line).rounded(px(12.)).shadow_lg()
}

pub fn heading(text: impl Into<SharedString>, c: &Colors) -> Div {
    div().text_size(px(11.5)).line_height(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(c.low).child(text.into())
}

pub fn field(state: &Entity<InputState>, c: &Colors) -> Div {
    div()
        .h(px(38.))
        .px(px(3.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .border_1()
        .border_color(c.line)
        .bg(c.panel)
        .text_size(px(14.))
        .child(Input::new(state).appearance(false).bordered(false).focus_bordered(false))
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_size(px(20.)).line_height(px(27.)).font_weight(FontWeight::BOLD).child(text.into())
}

pub fn empty(name: &str, text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .size_full()
        .p(px(24.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .text_color(c.low)
        .child(icon(name, 30., c.low).opacity(0.55))
        .child(div().max_w(px(380.)).text_center().text_size(px(13.5)).child(text.into()))
}

pub fn block(title: &'static str, c: &Colors) -> Div {
    div().child(div().pb(px(6.)).child(heading(title, c)))
}

pub fn chip(text: impl Into<SharedString>, color: Hsla, c: &Colors) -> Div {
    div()
        .px(px(7.))
        .flex_none()
        .rounded(px(6.))
        .bg(color.opacity(if c.dark { 0.22 } else { 0.12 }))
        .text_color(ink(color, c))
        .text_size(px(11.5))
        .line_height(px(19.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

pub fn dot(size: f32, color: impl Into<Hsla>) -> Div {
    div().size(px(size)).flex_none().rounded_full().bg(color.into())
}

pub fn pill(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, c: &Colors) -> Stateful<Div> {
    let (label, hover) = (label.into(), c.line);
    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.))
        .rounded(px(7.))
        .bg(if on { c.soft } else { c.hover })
        .text_size(px(12.5))
        .text_color(if on { c.accent } else { c.mid })
        .cursor_pointer()
        .when(!on, |pill| pill.hover(move |style| style.bg(hover)))
        .when(!label.is_empty(), |pill| pill.child(label))
}
