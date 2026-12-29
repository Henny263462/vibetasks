use crate::data::{Data, data};
use crate::days::now;
use crate::renew::Renew;
use crate::saved::Saved;
use crate::shelf::shelf;
use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task};
use jiff::tz::TimeZone;
use std::time::Duration;
use vibetasks_core::remind::{Ring, Wish, rings};
use vibetasks_lang::{many, tf};
use vibetasks_store::book::Book;
use vibetasks_win::{Bell, Home, forget, sync};

const ID: &str = "VibeTasks";
const NAMES: usize = 3;

pub struct Bells {
    last: Option<Vec<Bell>>,
    work: Option<Task<()>>,
    _watch: [Subscription; 2],
}

struct Place(#[allow(dead_code)] Entity<Bells>);

impl Global for Place {}

fn id() -> &'static str {
    if crate::saved::is_own() { ID } else { "VibeTasks.Test" }
}

fn bell(book: &Book, ring: &Ring) -> Option<Bell> {
    let count = ring.tasks.len();
    let title = match ring.away {
        0 => many(count, "1 task for today", "{} tasks for today"),
        1 => many(count, "1 task for tomorrow", "{} tasks for tomorrow"),
        days => tf("Exam in {} days", &[&days]),
    };
    let names = ring.tasks.iter().filter_map(|id| book.task(*id)).take(NAMES).map(|task| {
        let subject = task.subject.and_then(|id| book.subject(id));
        subject.map_or_else(|| task.title.clone(), |subject| format!("{}: {}", subject.name, task.title))
    });
    let names: Vec<_> = names.collect();
    let rest = if count > names.len() { " …" } else { "" };
    let at = ring.at.to_zoned_datetime(TimeZone::system()).ok()?.timestamp().as_second();
    Some(Bell { at, title, note: format!("{}{rest}", names.join(" · ")) })
}

fn list(book: &Book, saved: &Saved) -> Vec<Bell> {
    let wish = Wish { evening: saved.evening, morning: saved.morning, ahead: saved.ahead };
    rings(&book.tasks, wish, now()).iter().filter_map(|ring| bell(book, ring)).collect()
}

pub fn clear() {
    let folder = crate::saved::folder();
    let done = sync(&Home { id: id(), folder: &folder, exe: None }, &[]).and_then(|_| forget(id()));
    if let Err(error) = done {
        eprintln!("{error:#}");
    }
}

impl Bells {
    pub fn install(cx: &mut App) {
        if std::env::var_os("VIBETASKS_DRIVE").is_some() {
            return;
        }
        let (book, saved) = (data(cx), shelf(cx));
        let entity = cx.new(|cx: &mut Context<Self>| {
            let watch = [cx.observe(&book, |bells, _, cx| bells.look(cx)), cx.observe(&saved, |bells, _, cx| bells.look(cx))];
            Self { last: None, work: None, _watch: watch }
        });
        entity.update(cx, |bells, cx| bells.look(cx));
        cx.set_global(Place(entity));
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let data: &Data = data(cx).read(cx);
        let bells = list(&data.book, &shelf(cx).read(cx).saved);
        if self.last.as_ref() == Some(&bells) {
            return;
        }
        self.last = Some(bells.clone());
        self.work = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let folder = crate::saved::folder();
            let exe = std::env::current_exe().ok().filter(|_| Renew::official());
            let work = cx.background_executor().spawn(async move { sync(&Home { id: id(), folder: &folder, exe: exe.as_deref() }, &bells) });
            if let Err(error) = work.await {
                eprintln!("{error:#}");
            }
        }));
    }
}
