use crate::data::data;
use crate::stage::stage;
use crate::ui::window::Main;
use gpui::{
    AnyWindowHandle, App, AsyncApp, Entity, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput,
    Point, ScrollDelta, ScrollEvent, Window, point, px,
};
use serde::Deserialize;
use std::time::Duration;
use vibetasks_core::Id;
use vibetasks_store::book::{Book, Change};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Say(String),
    Book(Book),
    Open(Id),
    Small,
    Key(String),
    Type(String),
    Click([f32; 2]),
    Double([f32; 2]),
    Right([f32; 2]),
    Hover([f32; 2]),
    Drag(Vec<[f32; 2]>),
    Scroll([f32; 4]),
    Shot(String),
    Desk(Option<[f32; 2]>, String),
    Wait(u64),
    Part(usize),
    Turn(bool),
    Made(String),
}

fn at(spot: [f32; 2]) -> Point<Pixels> {
    point(px(spot[0]), px(spot[1]))
}

fn send(input: PlatformInput, window: &mut Window, cx: &mut App) {
    window.dispatch_event(input, cx);
}

fn go(spot: [f32; 2], pressed: bool, window: &mut Window, cx: &mut App) {
    let button = pressed.then_some(MouseButton::Left);
    send(PlatformInput::MouseMove(MouseMoveEvent { position: at(spot), pressed_button: button, modifiers: Modifiers::default() }), window, cx);
}

fn press(spot: [f32; 2], button: MouseButton, count: usize, window: &mut Window, cx: &mut App) {
    let event = MouseDownEvent { button, position: at(spot), modifiers: Modifiers::default(), click_count: count, first_mouse: false };
    send(PlatformInput::MouseDown(event), window, cx);
}

fn lift(spot: [f32; 2], button: MouseButton, count: usize, window: &mut Window, cx: &mut App) {
    send(PlatformInput::MouseUp(MouseUpEvent { button, position: at(spot), modifiers: Modifiers::default(), click_count: count }), window, cx);
}

fn draw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

pub fn start(handle: AnyWindowHandle, main: Entity<Main>, cx: &mut App) {
    let Some(path) = std::env::var_os("VIBETASKS_DRIVE") else { return };
    let steps: Vec<Step> =
        std::fs::read(path).map_err(anyhow::Error::from).and_then(|text| Ok(serde_json::from_slice(&text)?)).expect("drive script");
    cx.spawn(async move |cx: &mut AsyncApp| {
        let mut in_desk = false;
        for step in steps {
            if let Step::Turn(desk) = step {
                in_desk = desk;
            }
            let pause = match &step {
                Step::Wait(time) => *time,
                _ => 0,
            };
            let handle = cx.update(|cx| if in_desk { main.read(cx).desk_window() } else { stage(cx).read(cx).quick }).unwrap_or(handle);
            let done = handle.update(cx, |_, window, cx| run(step, &main, window, cx));
            if let Err(error) = done {
                eprintln!("{error:#}");
            }
            cx.background_executor().timer(Duration::from_millis(pause.max(8))).await;
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn run(step: Step, main: &Entity<Main>, window: &mut Window, cx: &mut App) {
    draw(window, cx);
    match step {
        Step::Say(text) => main.update(cx, |main, cx| main.say(text, false, cx)),
        Step::Book(book) => data(cx).update(cx, |data, cx| {
            let subjects = book.lists.into_iter().map(Change::List).chain(book.subjects.into_iter().map(Change::Subject));
            let lessons = book.lessons.into_iter().map(Change::Lesson);
            let changes = subjects.chain(lessons).chain(book.tasks.into_iter().map(Change::Task)).chain([Change::Frame(book.frame)]);
            data.make(changes.collect(), cx);
        }),
        Step::Open(id) => main.update(cx, |main, cx| main.pick(Some(id), window, cx)),
        Step::Small => cx.defer(crate::ui::capture::open),
        Step::Key(keys) => {
            for part in keys.leak().split(' ') {
                window.dispatch_keystroke(Keystroke::parse(part).expect("keys"), cx);
                draw(window, cx);
            }
        }
        Step::Type(text) => {
            for letter in text.chars() {
                let key = if letter == '\n' { "enter".to_string() } else { letter.to_lowercase().to_string() };
                let char = (letter != '\n').then(|| letter.to_string());
                window.dispatch_keystroke(
                    Keystroke { modifiers: Modifiers::default(), key: if letter == ' ' { "space".into() } else { key }, key_char: char },
                    cx,
                );
                draw(window, cx);
            }
        }
        Step::Click(spot) | Step::Double(spot) | Step::Right(spot) if matches!(step, Step::Click(_) | Step::Double(_) | Step::Right(_)) => {
            let button = if matches!(step, Step::Right(_)) { MouseButton::Right } else { MouseButton::Left };
            for count in 1..=if matches!(step, Step::Double(_)) { 2 } else { 1 } {
                go(spot, false, window, cx);
                draw(window, cx);
                press(spot, button, count, window, cx);
                draw(window, cx);
                lift(spot, button, count, window, cx);
                draw(window, cx);
            }
        }
        Step::Click(_) | Step::Double(_) | Step::Right(_) => {}
        Step::Hover(spot) => go(spot, false, window, cx),
        Step::Drag(spots) => {
            let (first, last) = (spots[0], spots[spots.len() - 1]);
            go(first, false, window, cx);
            draw(window, cx);
            press(first, MouseButton::Left, 1, window, cx);
            for spot in spots {
                go(spot, true, window, cx);
                draw(window, cx);
            }
            lift(last, MouseButton::Left, 1, window, cx);
        }
        Step::Scroll([x, y, right, down]) => scroll([x, y], [-right, -down], window, cx),
        Step::Shot(path) => match window.render_to_image() {
            Ok(image) => image.save(path).expect("shot"),
            Err(error) => eprintln!("shot: {error:#}"),
        },
        Step::Wait(_) | Step::Turn(_) => {}
        Step::Made(path) => std::fs::write(path, main.read(cx).made_link(cx)).expect("link"),
        Step::Part(part) => main.update(cx, |main, cx| main.settings(part, window, cx)),
        Step::Desk(spot, path) => {
            let Some(handle) = main.read(cx).desk_window() else { return eprintln!("no settings window") };
            let _ = handle.update(cx, |_, window, cx| {
                draw(window, cx);
                if let Some(spot) = spot {
                    go(spot, false, window, cx);
                    draw(window, cx);
                    press(spot, MouseButton::Left, 1, window, cx);
                    lift(spot, MouseButton::Left, 1, window, cx);
                    draw(window, cx);
                }
                if !path.is_empty() {
                    window.render_to_image().expect("image").save(path).expect("shot");
                }
            });
        }
    }
    draw(window, cx);
}

fn scroll(spot: [f32; 2], by: [f32; 2], window: &mut Window, cx: &mut App) {
    go(spot, false, window, cx);
    let event = ScrollEvent { position: at(spot), delta: ScrollDelta::Pixels(at(by)), ..ScrollEvent::default() };
    send(PlatformInput::Scroll(event), window, cx);
}
