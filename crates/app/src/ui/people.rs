use super::share::{DAYS, Share, USES};
use super::widgets::{block, card, chip, choice, choices, field, heading, icon, link as words, main_button, pill, quiet_button, small_icon, tip};
use crate::link::link;
use crate::theme::{Colors, colors};
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px};
use vibetasks_lang::{t, tf};
use vibetasks_sync::vibesync::{Member, Role, Shared, fingerprint};

fn title(role: Role) -> &'static str {
    match role {
        Role::Owner => t("Owner"),
        Role::Editor => t("Can edit"),
        Role::Viewer => t("Can only read"),
    }
}

impl Share {
    fn member(&self, member: &Member, me: i64, owns: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (id, role) = (member.id, member.role);
        let other = if role == Role::Editor { Role::Viewer } else { Role::Editor };
        let name = if id == me { tf("{} (you)", &[&member.name]) } else { member.name.clone() };
        let names = div()
            .id(("member", id as usize))
            .flex_1()
            .min_w_0()
            .line_height(px(18.))
            .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
            .child(div().truncate().text_size(px(12.5)).text_color(c.low).child(member.email.clone()))
            .tooltip(tip(tf("Key {}", &[&fingerprint(&member.public.0)]), ""));
        let row = div().py(px(7.)).flex().items_center().gap(px(8.)).border_b_1().border_color(c.line).child(names);
        let row = row.when(!member.accepted, |row| row.child(chip(t("Invited"), c.low.into(), c)));
        if !owns || role == Role::Owner {
            return row.child(div().text_size(px(12.5)).text_color(c.low).child(title(role)));
        }
        row.child(
            pill(("role", id as usize), title(role), false, c)
                .tooltip(tip(t("Click to change"), ""))
                .on_click(cx.listener(move |share, _, _, cx| share.set_role(id, other, cx))),
        )
        .child(
            small_icon(("member-x", id as usize), "x", c)
                .size(px(26.))
                .tooltip(tip(t("Remove from the list"), ""))
                .on_click(cx.listener(move |share, _, _, cx| share.remove(id, cx))),
        )
    }

    fn old_link(&self, at: usize, link: &Shared, c: &Colors, cx: &mut Context<Self>) -> Div {
        let id = link.id.clone();
        let days = (link.ends - jiff::Timestamp::now().as_second()).max(0) / 86400 + 1;
        let text = tf("Link: {}, for {} more people, {} more days", &[&title(link.role), &link.uses, &days]);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .text_color(c.mid)
            .child(icon("link", 14., c.low))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .child(
                small_icon(("link-x", at), "x", c)
                    .size(px(26.))
                    .tooltip(tip(t("Make this link invalid"), ""))
                    .on_click(cx.listener(move |share, _, _, cx| share.cut_link(id.clone(), cx))),
            )
    }

    fn invites(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let roles = [Role::Editor, Role::Viewer].map(|role| {
            choice(title(role), self.role == role, c).on_click(cx.listener(move |share, _, _, cx| {
                share.role = role;
                cx.notify();
            }))
        });
        let send = quiet_button("invite", t("Invite"), c).on_click(cx.listener(|share, _, window, cx| share.invite(window, cx)));
        let made = self.made.as_ref().map(|made| {
            let copy = main_button("copy", if self.copied { t("Copied") } else { t("Copy") }, c).h(px(32.)).rounded(px(8.));
            let line = div().pl(px(11.)).pr(px(4.)).h(px(40.)).flex().items_center().gap(px(9.)).rounded(px(10.)).bg(c.hover);
            div()
                .child(
                    line.child(div().flex_1().min_w_0().truncate().text_size(px(13.)).child(made.clone()))
                        .child(copy.on_click(cx.listener(|share, _, _, cx| share.copy(cx)))),
                )
                .child(
                    div()
                        .pt(px(6.))
                        .text_size(px(12.5))
                        .text_color(c.low)
                        .child(tf("Whoever has this link can join: up to {} people, for {} days.", &[&USES, &DAYS])),
                )
        });
        let new = quiet_button("make-link", t("Create a link"), c).on_click(cx.listener(|share, _, _, cx| share.make_link(cx)));
        let links: Vec<_> = self.links.iter().enumerate().map(|(at, link)| self.old_link(at, link, c, cx)).collect();
        block(t("Invite"), c)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex().child(choices(c).children(roles)))
            .child(div().flex().gap(px(8.)).child(div().flex_1().min_w_0().child(field(&self.email, c))).child(send))
            .child(match made {
                Some(made) => made,
                None => div().flex().child(new),
            })
            .children(links)
    }
}

impl Render for Share {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let own = link(cx).read(cx);
        let (place, me) = (own.place(self.list), own.sync.as_ref().and_then(|sync| sync.me()).map_or(0, |me| me.id));
        let owns = place.as_ref().is_some_and(|place| place.role == Role::Owner);
        let name = place.map(|place| place.name).unwrap_or_default();
        let members: Vec<_> = self.members.iter().map(|member| self.member(member, me, owns, &c, cx)).collect();
        let (shut, done, ask, list) = (self.main.clone(), self.main.clone(), self.main.clone(), self.list);
        let head = div()
            .pb(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon("users", 20., c.accent))
            .child(div().flex_1().min_w_0().truncate().line_height(px(26.)).text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(name))
            .child(small_icon("editor-x", "x", &c).on_click(move |_, window, cx| drop(shut.update(cx, |main, cx| main.shut_editor(window, cx)))));
        let leave = words("list-leave", if owns { t("Delete list") } else { t("Leave list") }, &c).text_color(c.danger);
        let foot = div()
            .pt(px(6.))
            .flex()
            .items_center()
            .child(leave.on_click(move |_, _, cx| drop(ask.update(cx, |main, cx| main.ask_leave(list, cx)))))
            .child(div().flex_1())
            .child(
                main_button("share-done", t("Close"), &c)
                    .on_click(move |_, window, cx| drop(done.update(cx, |main, cx| main.shut_editor(window, cx)))),
            );
        let invites = owns.then(|| self.invites(&c, cx));
        card(&c).id("editor").occlude().w(px(500.)).max_w_full().max_h_full().overflow_y_scroll().p(px(24.)).child(head).child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .when(owns, |form| form.child(block(t("Name"), &c).child(field(&self.name, &c))))
                .child(div().child(heading(t("Members"), &c)).children(members))
                .children(invites)
                .children(self.note.clone().map(|note| div().text_size(px(13.)).text_color(c.danger).child(note)))
                .child(foot),
        )
    }
}
