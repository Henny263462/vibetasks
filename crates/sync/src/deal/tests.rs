use super::*;
use serde_json::{Value, json};

const KEY: &str = "tasks/00000000000000000000000000000001";

fn rows(value: Value) -> Rows {
    match value {
        Value::Object(fields) => Rows::from([(KEY.into(), fields)]),
        _ => Rows::new(),
    }
}

fn run(base: Value, own: Value, theirs: Value, edit: bool) -> Deal {
    deal(&rows(base), &rows(own), &rows(theirs), edit, &BTreeSet::new())
}

#[test]
fn both_sides_may_change_different_fields() {
    let deal = run(json!({"t": 1, "d": 1}), json!({"t": 2, "d": 1}), json!({"t": 1, "d": 3}), true);
    assert_eq!((deal.put, deal.take), (rows(json!({"t": 2})), rows(json!({"d": 3}))));
    let deal = run(json!({"t": 1}), json!({"t": 2}), json!({"t": 3}), true);
    assert_eq!((deal.put, deal.take), (rows(json!({"t": 2})), Rows::new()));
}

#[test]
fn deletes_only_what_was_known_before() {
    let one = json!({"t": 1});
    assert_eq!(run(one.clone(), one.clone(), Value::Null, true).drop, [KEY]);
    assert_eq!(run(one.clone(), Value::Null, one.clone(), true).cut, [KEY]);
    assert_eq!(run(Value::Null, one.clone(), Value::Null, true).put, rows(one.clone()));
    assert_eq!(run(Value::Null, Value::Null, one.clone(), true).take, rows(one.clone()));
    assert_eq!(run(one.clone(), json!({"t": 2}), Value::Null, true).put, rows(json!({"t": 2})));
    let veiled = BTreeSet::from([Id(1)]);
    assert_eq!(deal(&rows(one.clone()), &Rows::new(), &rows(one), true, &veiled), Deal::default());
}

#[test]
fn unknown_fields_of_newer_versions_stay() {
    let deal = run(json!({"t": 1, "new": 1}), json!({"t": 1}), json!({"t": 1, "new": 2}), true);
    assert_eq!(deal, Deal::default());
    let deal = run(json!({"t": 1}), json!({"t": 1, "new": 0}), json!({"t": 1, "new": 5}), true);
    assert_eq!((deal.put, deal.take), (Rows::new(), rows(json!({"new": 5}))));
}

#[test]
fn readers_get_the_state_of_the_others_and_lose_nothing() {
    let deal = run(json!({"t": 1}), json!({"t": 2}), json!({"t": 1}), false);
    assert_eq!((deal.put, deal.take, deal.lost), (Rows::new(), rows(json!({"t": 1})), vec![KEY.to_owned()]));
    let deal = run(json!({"t": 1}), Value::Null, json!({"t": 1}), false);
    assert_eq!((deal.cut, deal.take), (vec![], rows(json!({"t": 1}))));
    assert_eq!(run(Value::Null, json!({"t": 1}), Value::Null, false), Deal::default());
}

#[test]
fn what_could_not_be_taken_is_not_agreed() {
    let (base, own, theirs) = (rows(json!({"k": "a", "t": 1})), rows(json!({"k": "a", "t": 1})), rows(json!({"k": "odd", "t": 1, "x": 1})));
    let first = deal(&base, &own, &theirs, true, &BTreeSet::new());
    let next = agreed(&base, &own, &theirs, &first);
    assert_eq!(next, rows(json!({"k": "a", "t": 1, "x": 1})));
    assert!(deal(&next, &own, &theirs, true, &BTreeSet::new()).put.is_empty());
    assert!(agreed(&Rows::new(), &Rows::new(), &theirs, &Deal::default()).is_empty());
}
