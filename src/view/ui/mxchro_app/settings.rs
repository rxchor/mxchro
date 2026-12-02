use super::*;
use crate::{
    core::ports::SettingsError,
    view::{theme, ui::pages::settings::SettingsEvent},
};

impl MxchroApp {
    pub(super) fn handle_settings(&mut self, event: &SettingsEvent, cx: &mut Context<Self>) {
        if matches!(event, SettingsEvent::Back) {
            self.settings_open = false;
            cx.notify();
            return;
        }
        let Some(settings) = self.settings.begin_save(*event) else {
            return;
        };
        theme::apply(settings.theme, cx);
        self.sync_window_icon();
        if self.settings_bus.requests.send(settings).is_err() {
            self.finish_settings_save(Err(SettingsError::Write), cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn poll_settings(&mut self, cx: &mut Context<Self>) {
        if !self.settings.pending {
            return;
        }
        match self.settings_bus.updates.try_recv() {
            Ok(result) => self.finish_settings_save(result, cx),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.finish_settings_save(Err(SettingsError::Write), cx);
            }
        }
    }

    fn finish_settings_save(&mut self, result: Result<(), SettingsError>, cx: &mut Context<Self>) {
        self.notification_errors
            .extend(self.settings.finish_save(result));
        cx.notify();
    }
}
