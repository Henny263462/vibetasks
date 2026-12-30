use super::covers::{Menu, Question, Row};
use super::side::line;
use super::widgets::{heading, icon, link as words, small_icon, tip};
use super::window::{Main, Only, View};
use crate::data::data;
use crate::link::link;
use crate::theme::Colors;
use gpui::{ClickEvent, Context, Div, MouseButton, MouseDownEvent, Pixels, Point, Stateful, Window, div, prelude::*, px};
use vibetasks_core::Id;
use vibetasks_core::model::{List, Role, Task};
use vibetasks_lang::{t, tf};
use vibetasks_store::book::Change;
use vibetasks_sync::vibesync::Place;

impl Main {
    pub(super) fn enlisted(&mut self, list: Id, shares: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_editor(window, cx);
        self.go(View::Tasks, window, cx);
        self.only = Some(Only::List(list));
        if shares {
            self.share(list, window, cx);
        }
    }

    fn list_row(&self, list: &List, count: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, only) = (list.id, Some(Only::List(list.id)));
        let on = self.only == only && self.view == View::Tasks;
        line(div().id(("list", id.short())), on, c)
            .child(icon(if list.gone { "cloud-off" } else { "users" }, 16., if on { c.accent } else { c.low }))
            .child(div().flex_1().min_w_0().truncate().child(list.name.clone()))
            .when(count > 0, |row| row.child(div().text_size(px(12.)).text_color(c.low).child(count.to_string())))
            .on_mouse_down(MouseButton::Right, cx.listener(move |main, event: &MouseDownEvent, _, cx| main.list_menu(id, event.position, cx)))
            .on_click(cx.listener(move |main, _, window, cx| {
                main.go(View::Tasks, window, cx);
                main.only = only.filter(|_| !on);
            }))
    }

    fn invite_row(&self, at: usize, place: Place, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let from = tf("{} invites you to this list", &[&place.owner]);
        line(div().id(("invite", at)), false, c)
            .child(icon("mail", 16., c.accent))
            .child(div().flex_1().min_w_0().truncate().child(place.name.clone()))
            .child(div().size(px(7.)).flex_none().rounded_full().bg(c.main))
            .tooltip(tip(from, ""))
            .on_click(cx.listener(move |main, event: &ClickEvent, _, cx| {
                let answer = |icon, label: String, accepts: bool| {
                    let id = place.id.clone();
                    Row::new(icon, label, move |_, cx| {
                        let id = id.clone();
                        link(cx).update(cx, |link, cx| {
                            let Some(sync) = link.sync.clone() else { return };
                            let job = async move { if accepts { sync.accept_space(&id).await } else { sync.leave_space(&id).await } };
                            link.run(cx, job, |_, (), _| ());
                        });
                    })
                };
                let from = Row::new("mail", tf("From {}", &[&place.owner]), |_, _| ());
                let rows = vec![from, answer("check", tf("Join {}", &[&place.name]), true), answer("x", t("Decline").into(), false)];
                main.menu = Some(Menu { at: event.position(), rows });
                cx.notify();
            }))
    }

    pub(super) fn lists(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let (own, invites) = (link(cx).read(cx).is_in(), link(cx).read(cx).invites());
        let book = &data(cx).read(cx).book;
        if !own && book.lists.is_empty() {
            return None;
        }
        let open = |id: Id| book.tasks.iter().filter(|task| task.done.is_none() && task.list == Some(id)).count();
        let lists: Vec<_> = book.lists.iter().map(|list| (list.clone(), open(list.id))).collect();
        let lists: Vec<_> = lists.iter().map(|(list, count)| self.list_row(list, *count, c, cx)).collect();
        let invites: Vec<_> = invites.into_iter().enumerate().map(|(at, place)| self.invite_row(at, place, c, cx)).collect();
        let add = small_icon("add-list", "plus", c).size(px(24.)).tooltip(tip(t("New list or join one"), ""));
        let add = add.on_click(cx.listener(|main, event: &ClickEvent, _, cx| {
            let row = |icon, label, joins| {
                let main = cx.weak_entity();
                Row::new(icon, label, move |window, cx| drop(main.update(cx, |main, cx| main.enlist(joins, window, cx))))
            };
            let rows = vec![row("plus", t("New list"), false), row("link", t("Join with a link"), true)];
            main.menu = Some(Menu { at: event.position(), rows });
            cx.notify();
        }));
        let head = div().pl(px(10.)).pr(px(5.)).pt(px(18.)).pb(px(4.)).flex().flex_none().items_center();
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .child(head.child(heading(t("Shared lists"), c).flex_1()).when(own, |head| head.child(add)))
                .children(invites)
                .children(lists),
        )
    }

    pub(super) fn list_menu(&mut self, id: Id, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(list) = data(cx).read(cx).book.list(id).cloned() else { return };
        let main = cx.weak_entity();
        let ask = cx.weak_entity();
        let rows = if list.gone {
            vec![
                Row::new("task", t("Keep as my own tasks"), move |_, cx| drop(main.update(cx, |main, cx| main.adopt(id, cx)))),
                Row::new("trash", t("Delete"), move |_, cx| drop(ask.update(cx, |main, cx| main.forget(id, cx)))).bad(),
            ]
        } else {
            let end = if list.role == Role::Owner { ("trash", t("Delete for everyone")) } else { ("leave", t("Leave list")) };
            vec![
                Row::new("users", t("Members and links"), move |window, cx| drop(main.update(cx, |main, cx| main.share(id, window, cx)))),
                Row::new(end.0, end.1, move |_, cx| drop(ask.update(cx, |main, cx| main.ask_leave(id, cx)))).bad(),
            ]
        };
        self.menu = Some(Menu { at, rows });
        cx.notify();
    }

    fn adopt(&mut self, id: Id, cx: &mut Context<Self>) {
        data(cx).update(cx, |data, cx| {
            let own = data.book.tasks.iter().filter(|task| task.list == Some(id)).map(|task| Change::Task(Task { list: None, ..task.clone() }));
            let changes = own.chain([Change::NoList(id)]).collect();
            data.tell(t("These are your own tasks now."), changes, cx);
        });
    }

    fn forget(&mut self, id: Id, cx: &mut Context<Self>) {
        data(cx).update(cx, |data, cx| data.tell(t("Deleted"), data.book.drop_list(id), cx));
    }

    pub(super) fn ask_leave(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(list) = data(cx).read(cx).book.list(id).cloned() else { return };
        let owns = list.role == Role::Owner;
        let main = cx.weak_entity();
        self.question = Some(Question {
            title: if owns { tf("Delete {}?", &[&list.name]) } else { tf("Leave {}?", &[&list.name]) },
            text: if owns {
                t("The list ends for everyone and its tasks disappear here.")
            } else {
                t("Its tasks disappear here. The others keep them.")
            }
            .into(),
            yes: if owns { t("Delete") } else { t("Leave") }.into(),
            act: std::rc::Rc::new(move |window, cx| {
                let _ = main.update(cx, |main, cx| main.shut_editor(window, cx));
                link(cx).update(cx, |link, cx| {
                    let (Some(sync), space) = (link.sync.clone(), id.to_string()) else { return };
                    let job = async move { if owns { sync.remove_space(&space).await } else { sync.leave_space(&space).await } };
                    link.run(cx, job, move |_, (), cx| {
                        data(cx).update(cx, |data, cx| {
                            let changes = data.book.drop_list(id);
                            data.make(changes, cx);
                        });
                    });
                });
            }),
        });
        cx.notify();
    }

    pub(super) fn list_note(&self, list: &List, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let id = list.id;
        let line = div().min_h(px(44.)).px(px(13.)).py(px(10.)).flex().items_center().gap(px(12.)).rounded(px(11.)).bg(c.hover);
        let line = line.text_size(px(13.)).text_color(c.mid);
        if list.gone {
            let keep = words("list-keep", t("Keep as my own tasks"), c).on_click(cx.listener(move |main, _, _, cx| main.adopt(id, cx)));
            let drop = words("list-drop", t("Delete"), c).on_click(cx.listener(move |main, _, _, cx| main.forget(id, cx)));
            let text = t("This list is no longer shared with you. Its tasks are still here.");
            return Some(line.child(div().flex_1().min_w_0().child(text)).child(keep.text_color(c.accent)).child(drop));
        }
        (!list.may_edit()).then(|| line.child(icon("info", 15., c.low)).child(t("You can read this list and tick off its tasks for yourself.")))
    }
}
