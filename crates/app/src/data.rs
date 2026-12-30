use crate::days::{now, today};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Task as Work};
use jiff::civil::Date;
use std::time::Duration;
use vibetasks_core::Id;
use vibetasks_core::model::{Kind, Subject, Task};
use vibetasks_core::quick::{Around, Found, Pick, Wish, read};
use vibetasks_core::subjects;
use vibetasks_lang::{t, tf};
use vibetasks_store::book::{Book, Change};
use vibetasks_store::{Base, Bond, Opened, Store, Undo, backup, merge, open};
use vibetasks_sync::vibesync::Sync;
use vibetasks_sync::{Report, Round};

const BEAT: Duration = Duration::from_secs(15);

pub enum Told {
    Note(String),
    Bad(String),
    Done(String, Undo),
}

pub struct Data {
    pub book: Book,
    pub trouble: Option<String>,
    pub bond: Bond,
    pub turn: u64,
    base: Base,
    store: Option<Store>,
    kept: Option<Date>,
    _clock: Work<()>,
}

struct Shelf(Entity<Data>);

impl Global for Shelf {}

impl EventEmitter<Told> for Data {}

pub fn data(cx: &App) -> Entity<Data> {
    cx.global::<Shelf>().0.clone()
}

#[derive(Default)]
struct Start {
    book: Book,
    bond: Bond,
    base: Base,
    store: Option<Store>,
    trouble: Option<String>,
}

fn start() -> Start {
    match open(&crate::saved::folder()) {
        Ok(Opened { store, book, bond, base, broken, unread }) => {
            let trouble = match broken {
                Some(path) => Some(tf("Your tasks could not be read. The old file is kept as {}.", &[&path.display()])),
                None if unread > 0 => Some(tf("{} entries could not be read and are hidden. They stay in the file.", &[&unread])),
                None => None,
            };
            Start { book, bond, base, store: Some(store), trouble }
        }
        Err(error) => {
            let trouble = Some(tf("Your tasks cannot be opened right now: {}", &[&format!("{error:#}")]));
            Start { trouble, ..Start::default() }
        }
    }
}

impl Data {
    pub fn install(cx: &mut App) {
        let Start { book, bond, base, store, trouble } = start();
        let entity = cx.new(|cx: &mut Context<Self>| {
            let clock = cx.spawn(async move |this, cx| {
                let mut minute = now().minute();
                loop {
                    cx.background_executor().timer(BEAT).await;
                    let new = now().minute();
                    if new != minute && this.update(cx, Self::tick).is_err() {
                        return;
                    }
                    minute = new;
                }
            });
            Self { book, trouble, bond, turn: 0, base, store, kept: None, _clock: clock }
        });
        entity.update(cx, Self::tick);
        cx.set_global(Shelf(entity));
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let today = today();
        if self.store.is_some() && self.kept != Some(today) {
            self.kept = Some(today);
            if let Err(error) = backup::daily(&crate::saved::folder(), &self.book, today) {
                eprintln!("{error:#}");
            }
        }
        cx.notify();
    }

    pub fn round(&mut self, sync: &Sync, cx: &mut Context<Self>) -> anyhow::Result<Report> {
        let Self { store: Some(store), book, bond, base, .. } = self else { return Ok(Report::default()) };
        let report = Round { sync, store, book, bond, base }.run()?;
        if report.changed {
            cx.notify();
        }
        Ok(report)
    }

    pub fn bind(&mut self, bond: Bond) -> anyhow::Result<()> {
        if let Some(store) = &self.store {
            store.bind(&bond)?;
        }
        self.bond = bond;
        Ok(())
    }

    pub fn make(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) -> Option<Undo> {
        let Some(store) = &self.store else {
            cx.emit(Told::Bad(t("Nothing was saved, because your tasks cannot be opened. Restart VibeTasks.").into()));
            return None;
        };
        let changes = self.book.ready(changes);
        if let Err(error) = store.write(&changes) {
            cx.emit(Told::Bad(tf("Your tasks could not be saved: {}", &[&format!("{error:#}")])));
            return None;
        }
        let back = self.book.undo(&changes);
        self.book.make(changes);
        self.turn += 1;
        cx.notify();
        Some(back)
    }

    pub fn back(&mut self, undo: Undo, cx: &mut Context<Self>) {
        let changes = self.book.back(undo);
        self.make(changes, cx);
    }

    pub fn tell(&mut self, text: impl Into<String>, changes: Vec<Change>, cx: &mut Context<Self>) {
        if let Some(back) = self.make(changes, cx) {
            cx.emit(Told::Done(text.into(), back));
        }
    }

    pub fn read(&self, text: &str, wish: Wish) -> Found {
        let (book, today) = (&self.book, today());
        read(text, wish, &Around { subjects: &book.subjects, lessons: &book.lessons, frame: &book.frame, today })
    }

    pub fn named(&self, name: &str, changes: &mut Vec<Change>) -> Id {
        if let Some(subject) = self.book.named(name) {
            return subject.id;
        }
        let color = subjects::color(name, self.book.subjects.len()).into();
        let id = Id::fresh();
        changes.push(Change::Subject(Subject { id, name: name.into(), color, guest: false }));
        id
    }

    pub fn add(&mut self, found: Found, note: String, list: Option<Id>, cx: &mut Context<Self>) -> bool {
        let mut changes = Vec::new();
        let subject = found.subject.map(|pick| match pick {
            Pick::Own(id) => id,
            Pick::New(known) => self.named(t(known.name), &mut changes),
        });
        let Found { title, kind, due, .. } = found;
        changes.push(Change::Task(Task { id: Id::fresh(), title, note, subject, kind, due, list, made: Some(now()), ..Task::default() }));
        self.make(changes, cx).is_some()
    }

    pub fn flip(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(task) = self.book.task(id).cloned() else { return };
        let done = task.done.is_none().then(now);
        let text = match (done, task.kind) {
            (None, _) => t("Back on the list"),
            (_, Kind::Task) => t("Done!"),
            (_, Kind::Exam) => t("That exam is behind you."),
        };
        self.tell(text, vec![Change::Task(Task { done, hidden: false, ..task })], cx);
    }

    pub fn due(&mut self, id: Id, due: Option<Date>, cx: &mut Context<Self>) {
        if let Some(task) = self.book.task(id).cloned() {
            self.make(vec![Change::Task(Task { due, ..task })], cx);
        }
    }

    pub fn remove(&mut self, id: Id, cx: &mut Context<Self>) {
        let list = self.book.task(id).and_then(|task| self.book.list(task.list?)).filter(|list| !list.gone);
        let text = list.map_or_else(|| t("Deleted").into(), |list| tf("Deleted for everyone in {}", &[&list.name]));
        self.tell(text, vec![Change::NoTask(id)], cx);
    }

    pub fn next(&self, subject: Option<Id>) -> Option<Date> {
        self.book.frame.next_of(&self.book.lessons, subject?, today())
    }

    pub fn take(&mut self, other: Book, cx: &mut Context<Self>) {
        let changes = merge(&self.book, other, Id::fresh);
        let count = changes.len();
        match count {
            0 => cx.emit(Told::Note(t("Everything in this file is already here.").into())),
            _ => self.tell(tf("{} entries were added.", &[&count]), changes, cx),
        }
    }
}
