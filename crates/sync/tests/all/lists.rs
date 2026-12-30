use crate::host::{Device, Host, is_live, settle};
use vibetasks_core::Id;
use vibetasks_core::model::Role as Own;
use vibetasks_store::book::Change;
use vibetasks_sync::LIST;
use vibetasks_sync::vibesync::Role;

async fn shared(host: &Host, role: Role) -> (Device, Device, Id) {
    let (mut anna, mut ben) = (host.device("anna"), host.device("ben"));
    host.sign_up(&anna, "anna").await;
    host.sign_up(&ben, "ben").await;
    let list = anna.sync.make_space("9b", LIST).await.unwrap();
    let link = anna.sync.share_link(&list, role, 1, 7).await.unwrap();
    ben.sync.join(&link).await.unwrap();
    let list = Id::read(&list).unwrap();
    settle(&mut [&mut anna, &mut ben], |all| all.iter().all(|one| is_live(one) && one.book.list(list).is_some() && one.bond.book.is_some())).await;
    (anna, ben, list)
}

fn done(device: &Device, id: Id) -> Option<bool> {
    device.book.task(id).map(|task| task.done.is_some())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_task_is_ticked_off_by_everyone_alone() {
    let host = Host::start().await;
    let (mut anna, mut ben, list) = shared(&host, Role::Editor).await;
    let mut laptop = host.device("laptop");
    host.sign_in(&laptop, "ben").await;
    let own = ben.subject("Mathematik");
    let math = anna.subject("Mathe");
    let task = anna.task("S. 42", Some(math), Some(list));
    settle(&mut [&mut anna, &mut ben, &mut laptop], |all| {
        all[1..].iter().all(|one| one.book.task(task).is_some_and(|task| task.subject == Some(own)))
    })
    .await;
    ben.edit(task, |task| task.done = Some(vibetasks_core::Date::constant(2027, 1, 4).at(8, 0, 0, 0)));
    ben.edit(task, |task| task.note = "von Ben".into());
    settle(&mut [&mut anna, &mut ben, &mut laptop], |all| {
        all[0].book.task(task).is_some_and(|task| task.note == "von Ben") && done(all[2], task) == Some(true)
    })
    .await;
    assert_eq!((done(&anna, task), done(&ben, task)), (Some(false), Some(true)));
    let private = ben.task("nur für Ben", None, None);
    settle(&mut [&mut anna, &mut ben, &mut laptop], |all| all[2].book.task(private).is_some()).await;
    assert!(anna.book.task(private).is_none());
    ben.edit(private, |task| task.list = Some(list));
    settle(&mut [&mut anna, &mut ben, &mut laptop], |all| all.iter().all(|one| one.book.task(private).is_some_and(|task| task.list == Some(list))))
        .await;
    anna.make(vec![Change::NoTask(task)]);
    settle(&mut [&mut anna, &mut ben, &mut laptop], |all| all.iter().all(|one| one.book.task(task).is_none())).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn readers_change_nothing_for_others_and_keep_their_words() {
    let host = Host::start().await;
    let (mut anna, mut ben, list) = shared(&host, Role::Viewer).await;
    let task = anna.task("Aufsatz", None, Some(list));
    settle(&mut [&mut anna, &mut ben], |all| all[1].book.task(task).is_some()).await;
    assert_eq!(ben.book.list(list).unwrap().role, Own::Viewer);
    ben.edit(task, |task| task.title = "Aufsatz von Ben".into());
    settle(&mut [&mut anna, &mut ben], |all| all[1].titles() == ["Aufsatz", "Aufsatz von Ben"]).await;
    let copy = ben.book.tasks.iter().find(|task| task.title == "Aufsatz von Ben").unwrap();
    assert!(copy.list.is_none() && copy.id != task && anna.titles() == ["Aufsatz"]);
    ben.edit(task, |task| task.done = Some(vibetasks_core::Date::constant(2027, 1, 4).at(8, 0, 0, 0)));
    settle(&mut [&mut anna, &mut ben], |all| is_live(all[1])).await;
    assert_eq!((done(&anna, task), done(&ben, task)), (Some(false), Some(true)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_stays_after_the_owner_removed_it() {
    let host = Host::start().await;
    let (mut anna, mut ben, list) = shared(&host, Role::Editor).await;
    let task = anna.task("Plakat", None, Some(list));
    settle(&mut [&mut anna, &mut ben], |all| all[1].book.task(task).is_some()).await;
    anna.sync.remove_space(&list.to_string()).await.unwrap();
    settle(&mut [&mut anna, &mut ben], |all| all.iter().all(|one| one.book.list(list).is_some_and(|list| list.gone))).await;
    assert_eq!((anna.titles(), ben.titles()), (vec!["Plakat"], vec!["Plakat"]));
    ben.edit(task, |task| task.title = "Plakat allein".into());
    settle(&mut [&mut anna, &mut ben], |all| is_live(all[1])).await;
    assert_eq!((anna.titles(), ben.titles()), (vec!["Plakat"], vec!["Plakat allein"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn joining_again_after_leaving_deletes_nothing() {
    let host = Host::start().await;
    let (mut anna, mut ben, list) = shared(&host, Role::Editor).await;
    let task = anna.task("Plakat", None, Some(list));
    settle(&mut [&mut anna, &mut ben], |all| all[1].book.task(task).is_some()).await;
    ben.sync.leave_space(&list.to_string()).await.unwrap();
    let gone = ben.book.drop_list(list);
    ben.make(gone);
    settle(&mut [&mut anna, &mut ben], |all| all[1].book.list(list).is_none() && all[1].titles().is_empty()).await;
    let link = anna.sync.share_link(&list.to_string(), Role::Editor, 1, 7).await.unwrap();
    ben.sync.join(&link).await.unwrap();
    settle(&mut [&mut anna, &mut ben], |all| all.iter().all(|one| one.titles() == ["Plakat"])).await;
}
