use super::SettingsEvent;
use crate::{
    core::{dto::AppSettingsDTO, ports::SettingsError},
    view::i18n::text,
};

pub(in crate::view::ui) struct SettingsState {
    pub current: AppSettingsDTO,
    pub pending: bool,
    pub error: Option<String>,
}

impl SettingsState {
    pub fn new(current: AppSettingsDTO, load_error: Option<SettingsError>) -> Self {
        Self {
            current,
            pending: false,
            error: load_error.map(error_message),
        }
    }

    pub fn begin_save(&mut self, event: SettingsEvent) -> Option<AppSettingsDTO> {
        if self.pending {
            return None;
        }
        match event {
            SettingsEvent::Theme(theme) => self.current.theme = theme,
            SettingsEvent::Logo(logo) => self.current.logo = logo,
            SettingsEvent::Retry => {}
            SettingsEvent::Back => return None,
        }
        self.pending = true;
        self.error = None;
        Some(self.current)
    }

    pub fn finish_save(&mut self, result: Result<(), SettingsError>) -> Option<String> {
        self.pending = false;
        self.error = result.err().map(error_message);
        self.error.clone()
    }
}

fn error_message(error: SettingsError) -> String {
    text(match error {
        SettingsError::Read => "error.settings_read",
        SettingsError::Invalid => "error.settings_invalid",
        SettingsError::Write => "error.settings_write",
    })
}
