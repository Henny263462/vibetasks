use crate::deal::{Deal, agreed, deal, id_of};
use crate::shape::{TABLES, frame_key, gone, rows, take, whole};
use crate::{BOOK, LIST, join};
use anyhow::Result;
use serde_json::json;
use std::path::Path;
use vibesync::{Doc, Event, Events, Place, Setup, State, Sync};
use vibetasks_core::Id;
use vibetasks_core::model::{List, Role, Task};
use vibetasks_store::book::{Book, Change};
use vibetasks_store::{Base, Bond, Fields, Rows, Store, backup};

const META: &str = "meta";
const IT: &str = "it";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Need {
    #[default]
    Nothing,
    Space,
    Stranger,
    Removed,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub changed: bool,
    pub need: Need,
}

pub struct Round<'a> {
    pub sync: &'a Sync,
    pub store: &'a Store,
    pub book: &'a mut Book,
    pub bond: &'a mut Bond,
    pub base: &'a mut Base,
}

pub fn open(home: &Path, vault: Option<&Path>) -> vibesync::Result<(Sync, Events<Event>)> {
    let setup = Setup::new("vibetasks", home);
    Sync::open(match vault {
        Some(vault) => Setup { vault: vault.to_owned(), ..setup },
        None => setup,
    })
}

fn role(place: &Place) -> Role {
    match place.role {
        vibesync::Role::Viewer => Role::Viewer,
        vibesync::Role::Editor => Role::Editor,
        vibesync::Role::Owner => Role::Owner,
    }
}

fn read(doc: &Doc) -> Rows {
    let mut out = Rows::new();
    for name in TABLES {
        out.extend(doc.all::<Fields>(name).into_iter().map(|(id, fields)| (format!("{name}/{id}"), fields)));
    }
    out
}

fn write(doc: &Doc, deal: &Deal) -> vibesync::Result<()> {
    let parts = |key: &str| key.split_once('/').map(|(table, id)| (table.to_owned(), id.to_owned())).unwrap_or_default();
    for (key, fields) in &deal.put {
        let (table, id) = parts(key);
        doc.put(&table, &id, fields)?;
    }
    for key in &deal.cut {
        let (table, id) = parts(key);
        doc.cut(&table, &id)?;
    }
    Ok(())
}

impl Round<'_> {
    pub fn run(&mut self) -> Result<Report> {
        let Some(person) = self.sync.fingerprint() else { return Ok(Report::default()) };
        if !self.bond.person.is_empty() && self.bond.person != person {
            return Ok(Report { need: Need::Stranger, ..Report::default() });
        }
        let places = self.sync.spaces();
        let own = |place: &&Place| place.kind == BOOK && place.accepted && place.role == vibesync::Role::Owner;
        let Some(space) = places.iter().filter(own).filter_map(|place| Id::read(&place.id)).min() else {
            let need = match (self.sync.state(), self.bond.book) {
                (State::Live, None) => Need::Space,
                (State::Live, Some(_)) => Need::Removed,
                _ => Need::Nothing,
            };
            return Ok(Report { changed: self.lists(&places)?, need });
        };
        let mut changed = self.trade(space, None)?;
        if self.lists(&places)? {
            changed = true;
            self.trade(space, None)?;
        }
        let twins = join::twins(self.book);
        if !twins.is_empty() {
            self.keep(twins)?;
            self.trade(space, None)?;
            changed = true;
        }
        Ok(Report { changed, need: Need::Nothing })
    }

    fn keep(&mut self, changes: Vec<Change>) -> Result<()> {
        self.store.write(&changes)?;
        self.book.make(changes);
        Ok(())
    }

    fn lists(&mut self, places: &[Place]) -> Result<bool> {
        let mut changed = false;
        let open: Vec<(Id, &Place)> =
            places.iter().filter(|place| place.kind == LIST && place.accepted).filter_map(|place| Some((Id::read(&place.id)?, place))).collect();
        for (id, place) in &open {
            let list = List { id: *id, name: place.name.clone(), owner: place.owner.clone(), role: role(place), gone: false };
            if self.book.list(*id).is_none()
                && let Some(old) = self.base.remove(id)
            {
                self.store.agree(&[], *id, &old, &Rows::new())?;
            }
            if self.book.list(*id) != Some(&list) {
                self.keep(vec![Change::List(list)])?;
                changed = true;
            }
            changed |= self.trade(*id, Some(*id))?;
        }
        let lost = |list: &&List| !list.gone && !open.iter().any(|(id, _)| *id == list.id);
        let lost: Vec<Change> = self.book.lists.iter().filter(lost).map(|list| Change::List(List { gone: true, ..list.clone() })).collect();
        if self.sync.state() == State::Live && !lost.is_empty() {
            self.keep(lost)?;
            changed = true;
        }
        Ok(changed)
    }

    fn meet(&mut self, space: Id, theirs: &Rows) -> Result<bool> {
        if self.bond.book == Some(space) {
            return Ok(false);
        }
        let today = jiff::ZonedDateTime::now().date();
        if !self.book.is_empty() {
            backup::before(self.store.folder(), "before-sync", self.book, today)?;
        }
        let other = whole(theirs);
        let changes = join::join(self.book, &other);
        let changed = !changes.is_empty();
        self.keep(changes)?;
        let mut base = Rows::new();
        if other.lessons.is_empty() && !self.book.lessons.is_empty() {
            base.extend(theirs.get(frame_key()).map(|frame| (frame_key().to_owned(), frame.clone())));
        }
        let old = self.base.insert(space, base.clone()).unwrap_or_default();
        self.store.agree(&[], space, &old, &base)?;
        *self.bond = Bond { person: self.sync.fingerprint().unwrap_or_default(), book: Some(space) };
        self.store.bind(self.bond)?;
        Ok(changed)
    }

    fn trade(&mut self, space: Id, list: Option<Id>) -> Result<bool> {
        let name = space.to_string();
        if !self.sync.is_caught_up(&name) {
            return Ok(false);
        }
        let doc = self.sync.doc(&name, if list.is_some() { "list" } else { "book" })?;
        let (edit, is_known) = (doc.may_edit(), doc.one::<Fields>(META, IT).is_some());
        if !is_known && !edit {
            return Ok(false);
        }
        let theirs = read(&doc);
        let mut changed = list.is_none() && self.meet(space, &theirs)?;
        let old = self.base.get(&space).cloned().unwrap_or_default();
        let base = if is_known { old.clone() } else { Rows::new() };
        let deal = deal(&base, &rows(self.book, list), &theirs, edit, &self.store.veiled);
        if !is_known {
            doc.put(META, IT, &json!({ "version": 1 }))?;
        }
        write(&doc, &deal)?;
        if !is_known || !deal.put.is_empty() || !deal.cut.is_empty() {
            self.sync.save()?;
        }
        let copy = |key: &String| {
            let task = self.book.task(id_of(key)?).filter(|task| task.list.is_some())?.clone();
            Some(Change::Task(Task {
                id: Id::fresh(),
                list: None,
                hidden: false,
                subject: self.own(task.subject),
                label: String::new(),
                paint: String::new(),
                ..task
            }))
        };
        let mut changes: Vec<Change> = deal.lost.iter().filter_map(copy).collect();
        changes.extend(take(self.book, list, &deal.take));
        changes.extend(gone(self.book, &deal.drop));
        changes.retain(|change| self.book.against(change) != *change);
        changed |= !changes.is_empty();
        self.book.make(changes.clone());
        let new = agreed(&base, &rows(self.book, list), &theirs, &deal);
        self.store.agree(&changes, space, &old, &new)?;
        self.base.insert(space, new);
        Ok(changed)
    }

    fn own(&self, subject: Option<Id>) -> Option<Id> {
        subject.filter(|id| self.book.subject(*id).is_some_and(|subject| !subject.guest))
    }
}
