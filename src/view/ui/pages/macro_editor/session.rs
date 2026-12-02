use super::{
    EditorEvent, MacroEditorPage, action_form::ActionFormEvent, actions_list::ActionsListEvent,
    draft::MacroDraft, field_errors::EditorField, macro_form::MacroFormEvent,
};
use crate::{
    core::dto::{CollectionDTO, SaveMacroDTO},
    view::ui::components::app_select::AppSelectState,
};
use gpui_kit::{
    component::{input::InputEvent, select::SelectEvent},
    *,
};
use std::rc::Rc;

pub(in crate::view::ui) enum EditorIntent {
    Capture(EditorField),
    Save {
        old_key: Option<String>,
        config: SaveMacroDTO,
    },
    Cancel,
}

pub(in crate::view::ui) struct EditorSession {
    draft: MacroDraft,
    keys: Vec<String>,
    capture_enabled: bool,
    passive_input: bool,
    pending: bool,
    interaction_locked: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<EditorIntent> for EditorSession {}

impl EditorSession {
    pub fn new(
        draft: MacroDraft,
        keys: Vec<String>,
        capture_enabled: bool,
        passive_input: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subscriptions = vec![cx.subscribe(&draft.actions_list, |this, _, event, cx| {
            this.handle_action_list(event, cx)
        })];
        for (select, field) in [
            (&draft.trigger, EditorField::Trigger),
            (&draft.mode, EditorField::Mode),
            (&draft.collection, EditorField::Collection),
            (&draft.hotkey, EditorField::Hotkey),
            (&draft.action_key, EditorField::ActionKey),
        ] {
            subscriptions.push(cx.subscribe(select, move |this, _, event, cx| {
                let SelectEvent::Confirm(_) = event;
                this.set_error(field, None, cx);
            }));
        }
        subscriptions.push(cx.subscribe(&draft.wait, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.set_error(EditorField::Wait, None, cx);
            }
        }));
        Self {
            draft,
            keys,
            capture_enabled,
            passive_input,
            pending: false,
            interaction_locked: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn sync_catalog(
        &mut self,
        keys: &[String],
        collections: &[CollectionDTO],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.keys != keys {
            self.keys = keys.to_vec();
        }
        self.draft.sync_collections(collections, window, cx);
        cx.notify();
    }

    pub fn set_interaction(
        &mut self,
        pending: bool,
        interaction_locked: bool,
        cx: &mut Context<Self>,
    ) {
        if self.pending == pending && self.interaction_locked == interaction_locked {
            return;
        }
        self.pending = pending;
        self.interaction_locked = interaction_locked;
        let disabled = self.disabled();
        self.draft
            .actions_list
            .update(cx, |list, cx| list.set_disabled(disabled, cx));
        cx.notify();
    }

    pub fn set_error(&mut self, field: EditorField, error: Option<String>, cx: &mut Context<Self>) {
        self.draft.errors.set(field, error);
        cx.notify();
    }

    pub fn capture_select(&self, field: EditorField, cx: &App) -> Option<Entity<AppSelectState>> {
        match field {
            EditorField::Trigger => Some(self.draft.trigger.clone()),
            EditorField::ActionKey => Some(self.draft.action_key.clone()),
            EditorField::Hotkey if self.draft.collection.read(cx).selected_value().is_none() => {
                Some(self.draft.hotkey.clone())
            }
            _ => None,
        }
    }

    fn disabled(&self) -> bool {
        self.pending || self.interaction_locked
    }

    fn handle(&mut self, event: &EditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled() {
            return;
        }
        match event {
            EditorEvent::Form(MacroFormEvent::Capture(field)) => {
                cx.emit(EditorIntent::Capture(*field));
            }
            EditorEvent::Form(MacroFormEvent::SetOption(option, checked)) => {
                option.set(&mut self.draft.config, *checked);
            }
            EditorEvent::Form(MacroFormEvent::ClearHotkey) => {
                self.draft
                    .hotkey
                    .update(cx, |select, cx| select.set_selected_index(None, window, cx));
                self.draft.errors.set(EditorField::Hotkey, None);
            }
            EditorEvent::AddAction(ActionFormEvent::CaptureKey) => {
                cx.emit(EditorIntent::Capture(EditorField::ActionKey));
            }
            EditorEvent::AddAction(ActionFormEvent::AddKey(press)) => {
                let error = self.draft.add_key(*press, &self.keys, cx).err();
                self.draft.errors.set(EditorField::ActionKey, error);
                self.sync_actions(cx);
            }
            EditorEvent::AddAction(ActionFormEvent::AddWait) => {
                let error = self.draft.add_wait(cx).err();
                self.draft.errors.set(EditorField::Wait, error);
                self.sync_actions(cx);
            }
            EditorEvent::Save => {
                self.draft.errors.clear();
                match self.draft.read_config(cx) {
                    Ok(config) => cx.emit(EditorIntent::Save {
                        old_key: self.draft.old_key.clone(),
                        config,
                    }),
                    Err(error) => self.draft.errors.set(EditorField::Mode, Some(error)),
                }
            }
            EditorEvent::Cancel => cx.emit(EditorIntent::Cancel),
        }
        cx.notify();
    }

    fn handle_action_list(&mut self, event: &ActionsListEvent, cx: &mut Context<Self>) {
        if self.disabled() {
            return;
        }
        match *event {
            ActionsListEvent::Move { from, to } => {
                self.draft.move_action(from, to);
            }
            ActionsListEvent::Remove(index) if index < self.draft.config.actions.len() => {
                self.draft.config.actions.remove(index);
            }
            ActionsListEvent::Remove(_) => {}
        }
        self.sync_actions(cx);
        cx.notify();
    }

    fn sync_actions(&mut self, cx: &mut Context<Self>) {
        self.draft.actions_list.update(cx, |list, cx| {
            list.replace_actions(self.draft.config.actions.clone(), cx)
        });
        if !self.draft.config.actions.is_empty() {
            self.draft.errors.set(EditorField::Actions, None);
        }
    }
}

impl Render for EditorSession {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        MacroEditorPage {
            draft: self.draft.clone(),
            pending: self.pending,
            interaction_locked: self.interaction_locked,
            capture_enabled: self.capture_enabled,
            passive_input: self.passive_input,
            on_action: Rc::new(cx.listener(Self::handle)),
        }
    }
}
