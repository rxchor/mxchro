use crate::view::i18n::text;
use crate::view::ui::{
    collections::{
        hotkey::CollectionHotkeyDraft,
        name::{CollectionNameDraft, CollectionNameTarget},
    },
    components::{
        AppNotice, NoticeKind,
        collection_name_popover::CollectionNameEvent,
        collection_sidebar::{CollectionSidebar, SidebarEvent},
        collection_toolbar::CollectionEvent,
        hotkey_warnings::HotkeyWarnings,
        macro_card::MacroCardEvent,
    },
    pages::{
        home::{HomeEvent, HomePage, MacroFilter},
        macro_editor::{EditorIntent, EditorSession},
        settings::{SettingsPage, SettingsState},
    },
};
use crate::{
    adapters::{CommandBus, settings::SettingsBus},
    core::{
        commands::Command,
        dto::MacroEditDTO,
        ports::{CaptureSession, InputStatus, KeyCaptureBackend, WindowIconBackend},
        queries::{Query, Snapshot},
        request::Request,
    },
    view::error as backend_error,
};
use gpui_kit::{
    component::{ActiveTheme, WindowExt, input::InputEvent, select::SelectEvent},
    *,
};
use std::{
    rc::Rc,
    sync::{Arc, Mutex, mpsc::TryRecvError},
    time::Duration,
};
mod backend;
mod capture;
mod collections;
mod confirmation;
mod editor;
mod feedback;
mod home;
mod settings;
mod window_icon;
use capture::{ActiveCapture, CaptureTarget};
use confirmation::{DeleteTarget, PendingConfirmation};
use feedback::PendingOperation;

/// Owns application state and backend communication. Pages and components only
/// render controlled data and emit typed events back to this entity.
pub struct MxchroApp {
    command_bus: CommandBus,
    settings_bus: SettingsBus,
    settings: SettingsState,
    settings_open: bool,
    window_icon: Option<Box<dyn WindowIconBackend>>,
    window_icon_path: Option<&'static str>,
    key_capture: Option<Arc<dyn KeyCaptureBackend>>,
    passive_input: Option<Arc<Mutex<InputStatus>>>,
    input_status: InputStatus,
    capture: Option<ActiveCapture>,
    capture_notification: Option<CaptureSession>,
    data: Snapshot,
    filter: MacroFilter,
    editor: Option<Entity<EditorSession>>,
    collection_name: CollectionNameDraft,
    _collection_name_subscription: Subscription,
    collection_hotkey: Option<CollectionHotkeyDraft>,
    collection_hotkey_subscription: Option<Subscription>,
    sync_collection_hotkey: bool,
    notification_errors: Vec<String>,
    pending_operation: Option<PendingOperation>,
    backend_stopped_reported: bool,
    pending: bool,
    toggle_pending: bool,
    ready: bool,
    confirmation: Option<PendingConfirmation>,
    confirmation_id: u64,
    _poll: Task<()>,
}

impl MxchroApp {
    pub fn new(
        command_bus: CommandBus,
        settings_bus: SettingsBus,
        window_icon: Option<Box<dyn WindowIconBackend>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = SettingsState::new(settings_bus.initial, settings_bus.load_error);
        crate::view::theme::apply(settings.current.theme, cx);
        let notification_errors = settings.error.clone().into_iter().collect();
        cx.observe_window_activation(window, |this, window, cx| {
            let active = window.is_window_active();
            if let Some(backend) = &this.key_capture {
                backend.set_window_active(active);
            }
            if !active && this.capture.is_some() {
                this.cancel_capture(cx);
                cx.notify();
            }
        })
        .detach();
        let collection_name = CollectionNameDraft::new(window, cx);
        let collection_name_subscription = cx.subscribe_in(
            &collection_name.input,
            window,
            |this: &mut Self, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.collection_name.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => {
                    if let Some(target) = this.collection_name.target.clone() {
                        this.handle_collection_name(
                            &CollectionNameEvent::Submit(target),
                            window,
                            cx,
                        );
                    }
                }
                _ => {}
            },
        );
        let poll = cx.spawn_in(window, async |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if this
                    .update_in(cx, |this, window, cx| this.poll(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let mut app = Self {
            command_bus,
            settings_bus,
            settings,
            settings_open: false,
            window_icon,
            window_icon_path: None,
            key_capture: None,
            passive_input: None,
            input_status: InputStatus::Starting,
            capture: None,
            capture_notification: None,
            data: Snapshot::default(),
            filter: MacroFilter::All,
            editor: None,
            collection_name,
            _collection_name_subscription: collection_name_subscription,
            collection_hotkey: None,
            collection_hotkey_subscription: None,
            sync_collection_hotkey: true,
            notification_errors,
            pending_operation: None,
            backend_stopped_reported: false,
            pending: false,
            toggle_pending: false,
            ready: false,
            confirmation: None,
            confirmation_id: 0,
            _poll: poll,
        };
        app.sync_window_icon();
        app
    }

    pub fn with_passive_input(mut self, status: Arc<Mutex<InputStatus>>) -> Self {
        self.input_status = *status.lock().unwrap();
        self.passive_input = Some(status);
        self
    }
}

impl Render for MxchroApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_collection_selector(window, cx);
        let sidebar = CollectionSidebar {
            collections: self.data.collections.clone(),
            selected: (!self.settings_open && self.editor.is_none()).then(|| self.filter.clone()),
            name_form: self.collection_name.clone(),
            settings_open: self.settings_open,
            logo: crate::view::assets::logo_path(
                self.settings.current.logo,
                self.settings.current.theme,
            ),
            disabled: self.pending
                || !self.ready
                || self.capture.is_some()
                || self.confirmation.is_some(),
            navigation_disabled: self.pending || !self.ready || self.confirmation.is_some(),
            stable_pending: self.toggle_pending,
            on_action: Rc::new(
                cx.listener(|this, event, window, cx| this.handle_sidebar(event, window, cx)),
            ),
        };
        let mut main = div()
            .id("main")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4();
        if self.passive_input.is_some() {
            let warning = match self.input_status {
                InputStatus::Starting | InputStatus::Ready => None,
                InputStatus::NoDevices => Some(text("input.no_devices")),
                InputStatus::SessionInactive => Some(text("input.session_inactive")),
                InputStatus::DeviceUnavailable => Some(text("input.device_unavailable")),
                InputStatus::OutputUnavailable => Some(text("input.output_unavailable")),
            };
            if let Some(message) = warning {
                main = main.child(AppNotice::new(message, NoticeKind::Error));
            }
        }
        if !self.data.unsupported_macros.is_empty() {
            let triggers = self.data.unsupported_macros.join(", ");
            main = main.child(AppNotice::new(
                rust_i18n::t!("input.unsupported_macros", triggers = triggers).into_owned(),
                NoticeKind::Error,
            ));
        }
        if !self.data.hotkey_issues.is_empty() {
            main = main.child(HotkeyWarnings {
                issues: self.data.hotkey_issues.clone(),
                collections: self.data.collections.clone(),
            });
        }
        if self.settings_open {
            main = main.child(SettingsPage {
                settings: self.settings.current,
                pending: self.settings.pending,
                error: self.settings.error.clone(),
                on_action: Rc::new(
                    cx.listener(|this, event, _, cx| this.handle_settings(event, cx)),
                ),
            });
        } else if let Some(editor) = &self.editor {
            main = main.child(editor.clone());
        } else {
            main = main.child(HomePage {
                hotkey_issues: self.data.hotkey_issues.clone(),
                collection_name_form: self.collection_name.clone(),
                capture_enabled: self.key_capture.is_some(),
                collection_hotkey: self
                    .collection_hotkey
                    .as_ref()
                    .map(|draft| draft.select.clone()),
                macros: self.data.macros.clone(),
                collections: self.data.collections.clone(),
                filter: self.filter.clone(),
                pending: self.pending || self.capture.is_some() || self.confirmation.is_some(),
                ready: self.ready,
                stable_pending: self.toggle_pending,
                on_action: Rc::new(
                    cx.listener(|this, event, window, cx| this.handle_home(event, window, cx)),
                ),
            });
        }
        div()
            .size_full()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(sidebar)
            .child(main)
    }
}
