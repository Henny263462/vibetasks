use crate::host::{Device, Host, is_live, settle};
use vibetasks_core::Id;
use vibetasks_core::model::{Lesson, Task};
use vibetasks_store::book::Change;
use vibetasks_sync::vibesync::State;
use vibetasks_sync::{BOOK, Need};

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_of_one_person_become_the_same() {
    let host = Host::start().await;
    let (mut pc, mut laptop) = (host.device("pc"), host.device("laptop"));
    let math = pc.subject("Mathe");
    let first = pc.task("S. 42", Some(math), None);
    pc.make(vec![Change::Lesson(Lesson { id: Id::fresh(), subject: math, long: 2, ..Lesson::default() })]);
    let other = laptop.subject("mathe");
    laptop.task("S. 42", Some(other), None);
    laptop.task("Vokabeln", None, None);
    host.sign_up(&pc, "anna").await;
    settle(&mut [&mut pc], |all| is_live(all[0]) && all[0].bond.book.is_some()).await;
    host.sign_in(&laptop, "anna").await;
    settle(&mut [&mut pc, &mut laptop], |all| all[0].titles() == ["S. 42", "Vokabeln"] && all[0].book == all[1].book).await;
    assert_eq!((laptop.book.subjects.len(), laptop.book.lessons.len()), (1, 1));
    let copies = std::fs::read_dir(host.home("laptop").join("backup")).unwrap().count();
    assert_eq!(copies, 1);
    pc.edit(first, |task| task.note = "nur gerade".into());
    laptop.edit(first, |task| task.title = "S. 43".into());
    settle(&mut [&mut pc, &mut laptop], |all| {
        all.iter().all(|one| one.book.task(first).is_some_and(|task| task.title == "S. 43" && task.note == "nur gerade"))
    })
    .await;
    laptop.make(vec![Change::NoTask(first)]);
    settle(&mut [&mut pc, &mut laptop], |all| all.iter().all(|one| one.titles() == ["Vokabeln"])).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn work_without_a_server_and_restarts_lose_nothing() {
    let mut host = Host::start().await;
    let (mut pc, mut laptop) = (host.device("pc"), host.device("laptop"));
    host.sign_up(&pc, "anna").await;
    host.sign_in(&laptop, "anna").await;
    let task = pc.task("Referat", None, None);
    settle(&mut [&mut pc, &mut laptop], |all| all.iter().all(|one| one.titles() == ["Referat"] && is_live(one))).await;
    host.stop().await;
    let made = pc.task("offline PC", None, None);
    pc.edit(task, |task| task.due = Some(vibetasks_core::Date::constant(2027, 1, 8)));
    pc.round();
    laptop.edit(task, |task| task.note = "offline Laptop".into());
    drop(pc);
    let mut pc = Device::open(&host.home("pc"));
    assert!(pc.book.task(made).is_some());
    pc.edit(made, |task| task.note = "nach dem Neustart".into());
    host.again().await;
    let fine = |task: Option<&Task>| task.is_some_and(|task| task.note == "offline Laptop" && task.due.is_some());
    settle(&mut [&mut pc, &mut laptop], |all| {
        all.iter().all(|one| fine(one.book.task(task)) && one.book.task(made).is_some_and(|task| task.note == "nach dem Neustart"))
    })
    .await;
    assert_eq!(pc.book, laptop.book);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_space_or_store_deletes_nothing() {
    let host = Host::start().await;
    let mut pc = host.device("pc");
    host.sign_up(&pc, "anna").await;
    pc.task("bleibt", None, None);
    settle(&mut [&mut pc], |all| is_live(all[0]) && !all[0].base.is_empty()).await;
    drop(pc);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    std::fs::remove_dir_all(host.home("pc").join("sync")).unwrap();
    let mut pc = Device::open(&host.home("pc"));
    settle(&mut [&mut pc], |all| is_live(all[0])).await;
    assert_eq!(pc.titles(), ["bleibt"]);
    let space = pc.bond.book.unwrap().to_string();
    pc.sync.remove_space(&space).await.unwrap();
    for _ in 0..20 {
        let report = pc.round();
        assert_eq!((report.changed, pc.titles()), (false, vec!["bleibt"]));
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!((pc.sync.state(), pc.round().need), (State::Live, Need::Removed));
    pc.bond.book = None;
    settle(&mut [&mut pc], |all| is_live(all[0]) && all[0].bond.book.is_some()).await;
    assert_eq!(pc.titles(), ["bleibt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_spaces_at_once_end_in_one() {
    let host = Host::start().await;
    let (mut pc, mut laptop) = (host.device("pc"), host.device("laptop"));
    host.sign_up(&pc, "anna").await;
    pc.task("am PC", None, None);
    settle(&mut [&mut pc], |all| is_live(all[0]) && all[0].bond.book.is_some()).await;
    pc.sync.make_space("VibeTasks", BOOK).await.unwrap();
    host.sign_in(&laptop, "anna").await;
    laptop.task("am Laptop", None, None);
    settle(&mut [&mut pc, &mut laptop], |all| all[0].bond == all[1].bond && all.iter().all(|one| one.titles() == ["am Laptop", "am PC"])).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_account_does_not_get_the_tasks_by_itself() {
    let host = Host::start().await;
    let mut pc = host.device("pc");
    host.sign_up(&pc, "anna").await;
    pc.task("von Anna", None, None);
    settle(&mut [&mut pc], |all| is_live(all[0]) && all[0].bond.book.is_some()).await;
    pc.sync.sign_out().await.unwrap();
    assert_eq!(pc.titles(), ["von Anna"]);
    host.sign_up(&pc, "ben").await;
    assert_eq!(pc.round().need, Need::Stranger);
    assert!(pc.sync.spaces().is_empty() && pc.titles() == ["von Anna"]);
}
