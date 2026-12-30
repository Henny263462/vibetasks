use std::collections::BTreeSet;
use vibetasks_core::Id;
use vibetasks_store::{Fields, Rows};

#[derive(Debug, Default, PartialEq)]
pub struct Deal {
    pub put: Rows,
    pub cut: Vec<String>,
    pub take: Rows,
    pub drop: Vec<String>,
    pub lost: Vec<String>,
}

pub fn id_of(key: &str) -> Option<Id> {
    Id::read(key.split_once('/')?.1)
}

fn both(deal: &mut Deal, key: &str, base: Option<&Fields>, own: &Fields, theirs: &Fields, edit: bool) {
    let (mut put, mut take, mut lost) = (Fields::new(), Fields::new(), false);
    for (name, value) in own {
        let other = theirs.get(name);
        if other == Some(value) {
            continue;
        }
        let old = base.and_then(|base| base.get(name));
        let changed = old.is_some_and(|old| old != value);
        match other {
            Some(other) if !(changed && edit) => {
                lost |= changed && old != Some(other);
                lost |= changed && !edit;
                take.insert(name.clone(), other.clone());
            }
            _ if edit => drop(put.insert(name.clone(), value.clone())),
            _ => {}
        }
    }
    if !put.is_empty() {
        deal.put.insert(key.into(), put);
    }
    if !take.is_empty() {
        deal.take.insert(key.into(), take);
    }
    if lost {
        deal.lost.push(key.into());
    }
}

pub fn deal(base: &Rows, own: &Rows, theirs: &Rows, edit: bool, veiled: &BTreeSet<Id>) -> Deal {
    let mut deal = Deal::default();
    for key in own.keys().chain(theirs.keys()).collect::<BTreeSet<_>>() {
        let old = base.get(key);
        match (own.get(key), theirs.get(key)) {
            (Some(own), Some(theirs)) => both(&mut deal, key, old, own, theirs, edit),
            (Some(own), None) => {
                let changed = old.is_some_and(|old| own.iter().any(|(name, value)| old.get(name).is_some_and(|old| old != value)));
                match old {
                    None if !edit => {}
                    Some(_) if !(changed && edit) => {
                        deal.drop.push(key.clone());
                        if changed {
                            deal.lost.push(key.clone());
                        }
                    }
                    _ => drop(deal.put.insert(key.clone(), own.clone())),
                }
            }
            (None, Some(theirs)) if old.is_none() || !edit => drop(deal.take.insert(key.clone(), theirs.clone())),
            (None, Some(_)) if id_of(key).is_some_and(|id| veiled.contains(&id)) => {}
            (None, Some(_)) => deal.cut.push(key.clone()),
            (None, None) => {}
        }
    }
    deal
}

pub fn agreed(base: &Rows, own: &Rows, theirs: &Rows, deal: &Deal) -> Rows {
    let mut out = Rows::new();
    for (key, own) in own {
        let mut now = theirs.get(key).cloned().unwrap_or_default();
        now.extend(deal.put.get(key).cloned().unwrap_or_default());
        if now.is_empty() {
            continue;
        }
        let old = base.get(key);
        let stuck: Vec<String> = own.iter().filter(|(name, value)| now.get(*name) != Some(*value)).map(|(name, _)| name.clone()).collect();
        for name in stuck {
            match old.and_then(|old| old.get(&name)) {
                Some(old) => now.insert(name, old.clone()),
                None => now.remove(&name),
            };
        }
        out.insert(key.clone(), now);
    }
    out
}

#[cfg(test)]
mod tests;
