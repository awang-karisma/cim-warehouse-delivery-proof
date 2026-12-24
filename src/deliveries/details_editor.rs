//! The Responsible Staff and Courier section of the Delivery detail view:
//! two name fields, each with the names used before to pick from, and a save
//! button. Both names may stay empty; an upload never waits for them. Saving
//! edits the labels of the Delivery's messages already in Discord.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::{DeliveryDetails, DeliveryKey, KnownNames};

use crate::i18n::Message;
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

/// How many names used before are offered under a field.
const MAX_SUGGESTIONS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Staff,
    Courier,
}

enum State {
    Loading,
    Ready,
    Saving,
    Saved,
    Failed(Notice),
}

pub struct DeliveryDetailsEditor {
    key: DeliveryKey,
    make_engine: MakeEngine,
    staff: Entity<InputState>,
    courier: Entity<InputState>,
    known: KnownNames,
    /// The names as last loaded or saved.
    stored: DeliveryDetails,
    state: State,
    _subscriptions: Vec<Subscription>,
}

impl DeliveryDetailsEditor {
    pub fn new(
        key: DeliveryKey,
        make_engine: MakeEngine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let staff = cx.new(|cx| InputState::new(window, cx));
        let courier = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = [&staff, &courier]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        if matches!(this.state, State::Saved | State::Failed(_)) {
                            this.state = State::Ready;
                        }
                        cx.notify();
                    }
                })
            })
            .collect();
        let mut editor = Self {
            key,
            make_engine,
            staff,
            courier,
            known: KnownNames::default(),
            stored: DeliveryDetails::default(),
            state: State::Loading,
            _subscriptions: subscriptions,
        };
        editor.load(window, cx);
        editor
    }

    fn input(&self, field: Field) -> &Entity<InputState> {
        match field {
            Field::Staff => &self.staff,
            Field::Courier => &self.courier,
        }
    }

    /// The names as typed, trimmed; empty is not set.
    fn typed(&self, cx: &App) -> DeliveryDetails {
        let name = |input: &Entity<InputState>| Some(input.read(cx).value().to_string());
        DeliveryDetails {
            responsible_staff: name(&self.staff),
            courier: name(&self.courier),
        }
        .normalized()
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let make_engine = self.make_engine.clone();
        let key = self.key.clone();
        cx.spawn_in(window, async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let engine = make_engine()?;
                    Ok::<_, warehouse_delivery_proof::upload_engine::EngineError>((
                        engine.delivery_details(&key)?,
                        engine.known_names()?,
                    ))
                })
                .await;
            this.update_in(cx, |editor, window, cx| {
                match loaded {
                    Ok((details, known)) => {
                        for (field, name) in [
                            (Field::Staff, &details.responsible_staff),
                            (Field::Courier, &details.courier),
                        ] {
                            let value = name.clone().unwrap_or_default();
                            editor
                                .input(field)
                                .update(cx, |input, cx| input.set_value(value, window, cx));
                        }
                        editor.stored = details;
                        editor.known = known;
                        editor.state = State::Ready;
                    }
                    Err(error) => editor.state = State::Failed(error.notice().clone()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let details = self.typed(cx);
        let make_engine = self.make_engine.clone();
        let key = self.key.clone();
        self.state = State::Saving;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let saved = details.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let engine = make_engine()?;
                    engine.set_delivery_details(&key, &saved)?;
                    engine.known_names()
                })
                .await;
            this.update(cx, |editor, cx| {
                // The names are stored even when a label edit failed.
                editor.stored = details;
                match result {
                    Ok(known) => {
                        editor.known = known;
                        editor.state = State::Saved;
                    }
                    Err(error) => editor.state = State::Failed(error.notice().clone()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The names used before that start with, or contain, what is typed.
    fn suggestions(&self, field: Field, cx: &App) -> Vec<String> {
        let typed = self.input(field).read(cx).value().trim().to_lowercase();
        let known = match field {
            Field::Staff => &self.known.responsible_staff,
            Field::Courier => &self.known.couriers,
        };
        let mut matching: Vec<_> = known
            .iter()
            .filter(|name| name.to_lowercase() != typed && name.to_lowercase().contains(&typed))
            .collect();
        matching.sort_by_key(|name| !name.to_lowercase().starts_with(&typed));
        matching
            .into_iter()
            .take(MAX_SUGGESTIONS)
            .cloned()
            .collect()
    }

    fn field(&self, field: Field, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, id) = match field {
            Field::Staff => ("delivery-details-staff", "delivery-details-staff-pick"),
            Field::Courier => ("delivery-details-courier", "delivery-details-courier-pick"),
        };
        let busy = matches!(self.state, State::Loading | State::Saving);
        let picks = self
            .suggestions(field, cx)
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                Button::new((id, i))
                    .ghost()
                    .small()
                    .label(name.clone())
                    .disabled(busy)
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        let name = name.clone();
                        editor
                            .input(field)
                            .update(cx, |input, cx| input.set_value(name, window, cx));
                        if matches!(editor.state, State::Saved | State::Failed(_)) {
                            editor.state = State::Ready;
                        }
                        cx.notify();
                    }))
            });
        v_flex()
            .gap_1()
            .child(Label::new(cx.t(label)))
            .child(
                div()
                    .w_full()
                    .max_w(px(320.))
                    .child(Input::new(self.input(field)).small().cleanable(true)),
            )
            .child(h_flex().gap_1().flex_wrap().children(picks))
    }
}

impl Render for DeliveryDetailsEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = matches!(self.state, State::Loading | State::Saving);
        let unchanged = self.typed(cx) == self.stored;
        let save = Button::new("delivery-details-save")
            .small()
            .primary()
            .label(cx.t("delivery-details-save"))
            .disabled(busy || unchanged)
            .on_click(cx.listener(|editor, _, _, cx| editor.save(cx)));
        let status = match &self.state {
            State::Loading => Some(Label::new(cx.t("delivery-details-loading"))),
            State::Saving => Some(Label::new(cx.t("delivery-details-saving"))),
            State::Saved => Some(Label::new(cx.t("delivery-details-saved"))),
            State::Failed(notice) => {
                Some(Label::new(cx.message(&Message::from(notice))).text_color(cx.theme().danger))
            }
            State::Ready => None,
        };
        v_flex()
            .gap_2()
            .child(div().text_base().child(cx.t("delivery-details-heading")))
            .child(
                Label::new(cx.t("delivery-details-hint")).text_color(cx.theme().muted_foreground),
            )
            .child(self.field(Field::Staff, cx))
            .child(self.field(Field::Courier, cx))
            .child(h_flex().gap_2().child(save).children(status))
    }
}
