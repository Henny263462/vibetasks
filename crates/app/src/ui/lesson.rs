use super::subject::head;
use super::table::week_name;
use super::widgets::{block, card, choice, choices, dot, field, link, main_button, pill, quiet_button};
use super::window::{Editor, Main};
use crate::data::data;
use crate::days::SHORT;
use crate::theme::{Colors, hue};
use gpui::{Context, Div, Entity, Stateful, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibetasks_core::Id;
use vibetasks_core::hours::clock;
use vibetasks_core::model::{Lesson, Week};
use vibetasks_core::subjects::{SUBJECTS, of};
use vibetasks_lang::t;
use vibetasks_store::book::Change;

const LONGEST: u8 = 4;

pub struct LessonEdit {
    lesson: Lesson,
    subject: Entity<InputState>,
    room: Entity<InputState>,
    teacher: Entity<InputState>,
    _watch: [Subscription; 3],
}

impl Main {
    pub(super) fn edit_lesson(&mut self, id: Option<Id>, day: u8, hour: u8, window: &mut Window, cx: &mut Context<Self>) {
        let book = &data(cx).read(cx).book;
        let old = id.and_then(|id| book.lessons.iter().find(|lesson| lesson.id == id)).cloned();
        let lesson = old.unwrap_or(Lesson { day, hour, long: 1, ..Lesson::default() });
        let name = book.subject(lesson.subject).map(|subject| subject.name.clone()).unwrap_or_default();
        let mut input = |value: String, hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(value));
        let subject = input(name, t("For example Math"));
        let (room, teacher) = (input(lesson.room.clone(), t("For example 204")), input(lesson.teacher.clone(), t("If you like")));
        let watch = [&subject, &room, &teacher].map(|state| {
            cx.subscribe_in(state, window, |main, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => main.save_lesson(window, cx),
                _ => cx.notify(),
            })
        });
        subject.update(cx, |state, cx| state.focus(window, cx));
        self.editor = Some(Editor::Lesson(LessonEdit { lesson, subject, room, teacher, _watch: watch }));
        self.menu = None;
        cx.notify();
    }

    fn save_lesson(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Editor::Lesson(edit)) = &self.editor else { return };
        let text = |state: &Entity<InputState>| state.read(cx).value().trim().to_string();
        let (name, room, teacher) = (text(&edit.subject), text(&edit.room), text(&edit.teacher));
        let lesson = Lesson { room, teacher, ..edit.lesson.clone() };
        if name.is_empty() {
            return self.say(t("Choose a subject first."), true, cx);
        }
        if data(cx).read(cx).book.lessons.iter().any(|own| own.id != lesson.id && own.meets(&lesson)) {
            return self.say(t("There is already a lesson at this time."), true, cx);
        }
        self.shut_editor(window, cx);
        data(cx).update(cx, |data, cx| {
            let mut changes = Vec::new();
            let subject = data.named(&name, &mut changes);
            let id = if lesson.id.is_none() { Id::fresh() } else { lesson.id };
            changes.push(Change::Lesson(Lesson { id, subject, ..lesson }));
            data.make(changes, cx);
        });
    }

    fn shape(&self, name: String, on: bool, c: &Colors, cx: &mut Context<Self>, change: impl Fn(&mut Lesson) + 'static) -> Stateful<Div> {
        choice(name, on, c).on_click(cx.listener(move |main, _, _, cx| {
            if let Some(Editor::Lesson(edit)) = &mut main.editor {
                change(&mut edit.lesson);
            }
            cx.notify();
        }))
    }

    fn names(&self, edit: &LessonEdit, c: &Colors, cx: &mut Context<Self>) -> Div {
        let own = data(cx).read(cx).book.subjects.clone();
        let typed = edit.subject.read(cx).value().trim().to_lowercase();
        let known = SUBJECTS.iter().filter(|known| !own.iter().any(|subject| of(&subject.name).is_some_and(|own| own.name == known.name)));
        let all = own.iter().map(|subject| (subject.name.clone(), hue(&subject.color, c)));
        let all: Vec<_> = all.chain(known.map(|known| (t(known.name).to_string(), hue(known.color, c)))).take(18).collect();
        let pills = all.into_iter().enumerate().map(|(index, (name, color))| {
            let on = name.to_lowercase() == typed;
            pill(("name", index), "", on, c).child(dot(8., color)).child(name.clone()).on_click(cx.listener(move |main, _, window, cx| {
                let Some(Editor::Lesson(edit)) = &main.editor else { return };
                edit.subject.clone().update(cx, |state, cx| state.set_value(name.clone(), window, cx));
                cx.notify();
            }))
        });
        div().pt(px(9.)).flex().flex_wrap().gap(px(5.)).children(pills.collect::<Vec<_>>())
    }

    pub(super) fn draw_lesson(&self, edit: &LessonEdit, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (lesson, frame) = (&edit.lesson, data(cx).read(cx).book.frame.clone());
        let last = frame.hours.len() as u8;
        let days = (0..if frame.weekend { 7 } else { 5 })
            .map(|day| self.shape(t(SHORT[day as usize]).into(), lesson.day == day, c, cx, move |lesson| lesson.day = day));
        let days: Vec<_> = days.collect();
        let hours = (0..last).map(|hour| {
            self.shape(format!("{}.", hour + 1), lesson.hour == hour, c, cx, move |lesson| {
                lesson.hour = hour;
                lesson.long = lesson.long.min(last - hour);
            })
        });
        let hours: Vec<_> = hours.collect();
        let longs = (1..=LONGEST.min(last - lesson.hour.min(last - 1)))
            .map(|long| self.shape(long.to_string(), lesson.long == long, c, cx, move |lesson| lesson.long = long));
        let longs: Vec<_> = longs.collect();
        let weeks = [Week::Every, Week::A, Week::B]
            .map(|week| self.shape(week_name(week).into(), lesson.week == week, c, cx, move |lesson| lesson.week = week));
        let span = frame.span(lesson).map(|span| format!("{} – {}", clock(span.start), clock(span.end))).unwrap_or_default();
        let id = lesson.id;
        let gone = (!id.is_none()).then(|| {
            link("lesson-gone", t("Delete"), c).text_color(c.danger).on_click(cx.listener(move |main, _, window, cx| {
                main.shut_editor(window, cx);
                data(cx).update(cx, |data, cx| data.tell(t("Deleted"), vec![Change::NoLesson(id)], cx));
            }))
        });
        let foot = div()
            .pt(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .children(gone)
            .child(div().flex_1())
            .child(quiet_button("cancel", t("Cancel"), c).on_click(cx.listener(|main, _, window, cx| main.shut_editor(window, cx))))
            .child(main_button("save", t("Save"), c).on_click(cx.listener(|main, _, window, cx| main.save_lesson(window, cx))));
        let row = |name: &'static str, all: Vec<Stateful<Div>>| block(name, c).child(div().flex().child(choices(c).flex_wrap().children(all)));
        let form = div()
            .flex()
            .flex_col()
            .gap(px(15.))
            .child(block(t("Subject"), c).child(field(&edit.subject, c)).child(self.names(edit, c, cx)))
            .child(row(t("Day"), days))
            .child(row(t("Starts in lesson"), hours))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(14.))
                    .child(row(t("Number of lessons"), longs))
                    .child(div().pb(px(8.)).text_size(px(13.)).text_color(c.low).child(span)),
            )
            .when(frame.first_a.is_some() || lesson.week != Week::Every, |form| form.child(row(t("Week"), weeks.into())))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(block(t("Room"), c).flex_1().min_w_0().child(field(&edit.room, c)))
                    .child(block(t("Teacher"), c).flex_1().min_w_0().child(field(&edit.teacher, c))),
            )
            .child(foot);
        card(c)
            .id("editor")
            .occlude()
            .w(px(560.))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .child(head(if id.is_none() { t("New lesson") } else { t("Edit lesson") }, c, cx))
            .child(form)
    }
}
