#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod bells;
mod data;
mod days;
#[cfg(feature = "drive")]
mod drive;
mod entry;
mod link;
mod renew;
mod saved;
mod shelf;
mod stage;
mod theme;
mod tones;
mod ui;
mod why;

use gpui::{App, AppContext, Bounds, QuitMode, TitlebarOptions, Window, WindowBounds, WindowOptions, point, px, size};
use gpui_component::Root;
use shelf::shelf;
use stage::stage;
use ui::window::Main;
use vibetasks_win::{Call, call, only, set_autostart};

pub const NAME: &str = "VibeTasks";

pub const AGAIN: &str = "--again";
pub const QUIET: &str = "--quiet";
const QUIT: &str = "--quit";
const ADD: &str = "--add";
const REMOVE: &str = "--remove";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let has = |word| words.iter().any(|own| own == word);
    let folder = saved::folder();
    if has(QUIT) || has(REMOVE) {
        if call(&folder, Call::Quit) {
            only(&folder, 8000);
        }
        if has(REMOVE) {
            bells::clear();
            let _ = set_autostart(NAME, None, QUIET);
        }
        return;
    }
    let Some(_only) = only(&folder, if has(AGAIN) { 8000 } else { 0 }) else {
        if !has(QUIET) {
            call(&folder, if has(ADD) { Call::Add } else { Call::Show });
        }
        return;
    };
    let (quiet, add) = (has(QUIET), has(ADD));
    gpui_platform::application().with_quit_mode(QuitMode::Explicit).with_assets(assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        assets::load_fonts(cx);
        ui::form::bind_keys(cx);
        shelf::Shelf::install(cx);
        renew::Renew::install(cx);
        data::Data::install(cx);
        link::Link::install(cx);
        stage::Stage::install(cx);
        bells::Bells::install(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() && !shelf(cx).read(cx).saved.background {
                cx.quit();
            }
        })
        .detach();
        match (add, quiet && shelf(cx).read(cx).saved.background) {
            (true, _) => ui::capture::open(cx),
            (_, true) => theme::ready(cx),
            _ => open(cx),
        }
    });
}

pub fn keep(window: &mut Window, cx: &mut App) {
    let (full, place) = (window.is_maximized(), window.bounds());
    shelf(cx).update(cx, |shelf, _| {
        shelf.saved.full = full;
        if !full {
            let part = [place.origin.x, place.origin.y, place.size.width, place.size.height];
            shelf.saved.place = Some(part.map(|part| part.as_f32()));
        }
        shelf.saved.store();
    });
}

pub fn open(cx: &mut App) {
    let saved = shelf(cx).read(cx).saved.clone();
    let hidden = std::env::var_os("VIBETASKS_DRIVE").is_some();
    let middle = Bounds::centered(None, size(px(1180.), px(760.)), cx);
    let old = saved.place.map(|[x, y, wide, high]| Bounds::new(point(px(x), px(y)), size(px(wide), px(high))));
    let bounds = old.filter(|old| cx.displays().iter().any(|display| display.bounds().contains(&old.center()))).unwrap_or(middle);
    let options = WindowOptions {
        window_bounds: Some(if saved.full { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        window_min_size: Some(size(px(940.), px(560.))),
        titlebar: Some(TitlebarOptions { title: Some("VibeTasks".into()), appears_transparent: true, traffic_light_position: None }),
        show: !hidden,
        focus: !hidden,
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        theme::apply(window, cx);
        let main = cx.new(|cx| Main::new(window, cx));
        let kept = main.downgrade();
        let handle = window.window_handle();
        stage(cx).update(cx, |stage, _| stage.main = Some(handle));
        window.on_window_should_close(cx, move |window, cx| {
            keep(window, cx);
            let _ = kept.update(cx, |main, cx| {
                main.flush(cx);
                main.shut_desk(cx);
            });
            stage(cx).update(cx, |stage, _| stage.main = None);
            true
        });
        #[cfg(feature = "drive")]
        drive::start(window.window_handle(), main.clone(), cx);
        cx.new(|cx| Root::new(main, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}
