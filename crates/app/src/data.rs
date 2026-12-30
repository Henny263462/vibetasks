use crate::days::{now, today};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Task as Work};
use jiff::civil::Date;
use std::time::Duration;
use vibetasks_core::model::{Kind, Subject, Task};
use vibetasks_core::quick::{Around, Found, Pick, Wish, read};
use vibetasks_core::subjects;
use vibetasks_lang::{t, tf};
use vibetasks_store::book::{Book, Change};
use vibetasks_store::{Opened, Store, backup, merge, open};

const BEAT: Duration = Duration::from_secs(15);

pub enum Told {
    Note(String),
    Bad(String),
    Done(String, Vec<Change>),
}

pub struct Data {
    pub book: Book,
    pub trouble: Option<String>,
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

fn start() -> (Book, Option<Store>, Option<String>) {
    match open(&crate::saved::folder()) {
        Ok(Opened { store, book, broken, unread }) => {
            let trouble = match broken {
                Some(path) => Some(tf("Your tasks could not be read. The old file is kept as {}.", &[&path.display()])),
                None if unread > 0 => Some(tf("{} entries could not be read and are hidden. They stay in the file.", &[&unread])),
                None => None,
            };
            (book, Some(store), trouble)
        }
        Err(error) => (Book::default(), None, Some(tf("Your tasks cannot be opened right now: {}", &[&format!("{error:#}")]))),
    }
}

impl Data {
    pub fn install(cx: &mut App) {
        let (book, store, trouble) = start();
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
            Self { book, trouble, store, kept: None, _clock: clock }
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

    pub fn fresh(&mut self) -> u64 {
        self.store.as_mut().map_or(0, Store::fresh)
    }

    pub fn make(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) -> Option<Vec<Change>> {
        let Some(store) = &self.store else {
            cx.emit(Told::Bad(t("Nothing was saved, because your tasks cannot be opened. Restart VibeTasks.").into()));
            return None;
        };
        if let Err(error) = store.write(&changes) {
            cx.emit(Told::Bad(tf("Your tasks could not be saved: {}", &[&format!("{error:#}")])));
            return None;
        }
        let back = self.book.make(changes);
        cx.notify();
        Some(back)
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

    pub fn named(&mut self, name: &str, changes: &mut Vec<Change>) -> u64 {
        let same = |subject: &&Subject| subject.name.to_lowercase() == name.to_lowercase();
        if let Some(subject) = self.book.subjects.iter().find(same) {
            return subject.id;
        }
        let color = subjects::color(name, self.book.subjects.len()).into();
        let id = self.fresh();
        changes.push(Change::Subject(Subject { id, name: name.into(), color }));
        id
    }

    pub fn add(&mut self, found: Found, note: String, cx: &mut Context<Self>) -> bool {
        let mut changes = Vec::new();
        let subject = found.subject.map(|pick| match pick {
            Pick::Own(id) => id,
            Pick::New(known) => self.named(t(known.name), &mut changes),
        });
        let id = self.fresh();
        let Found { title, kind, due, .. } = found;
        changes.push(Change::Task(Task { id, title, note, subject, kind, due, made: Some(now()), ..Task::default() }));
        self.make(changes, cx).is_some()
    }

    pub fn flip(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(task) = self.book.task(id).cloned() else { return };
        let done = task.done.is_none().then(now);
        let text = match (done, task.kind) {
            (None, _) => t("Back on the list"),
            (_, Kind::Task) => t("Done!"),
            (_, Kind::Exam) => t("That exam is behind you."),
        };
        self.tell(text, vec![Change::Task(Task { done, ..task })], cx);
    }

    pub fn due(&mut self, id: u64, due: Option<Date>, cx: &mut Context<Self>) {
        if let Some(task) = self.book.task(id).cloned() {
            self.make(vec![Change::Task(Task { due, ..task })], cx);
        }
    }

    pub fn next(&self, subject: Option<u64>) -> Option<Date> {
        self.book.frame.next_of(&self.book.lessons, subject?, today())
    }

    pub fn take(&mut self, other: Book, cx: &mut Context<Self>) {
        let Some(store) = &mut self.store else { return };
        let changes = merge(&self.book, other, || store.fresh());
        let count = changes.len();
        match count {
            0 => cx.emit(Told::Note(t("Everything in this file is already here.").into())),
            _ => self.tell(tf("{} entries were added.", &[&count]), changes, cx),
        }
    }
}
