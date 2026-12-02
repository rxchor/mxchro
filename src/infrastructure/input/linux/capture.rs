use super::keys;
use crate::core::ports::{CaptureError, CaptureOutcome, CaptureSession, KeyCaptureBackend};
use evdev::KeyCode;
use std::{collections::HashSet, sync::Mutex};

#[derive(Default)]
pub(super) struct Capture(Mutex<State>);

#[derive(Default)]
struct State {
    available: bool,
    focused: bool,
    next: u32,
    session: Option<Session>,
    swallowed: HashSet<KeyCode>,
}

struct Session {
    token: CaptureSession,
    key: Option<KeyCode>,
    outcome: Option<CaptureOutcome>,
}

impl Capture {
    pub fn set_available(&self, available: bool) {
        let mut state = self.0.lock().unwrap();
        state.available = available;
        if !available {
            if let Some(session) = &mut state.session {
                session.outcome = Some(CaptureOutcome::Cancelled);
            }
            state.swallowed.clear();
        }
    }

    /// True means consume the edge for the macro engine, not for the desktop.
    pub fn intercept(&self, code: KeyCode, pressed: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        if !pressed {
            if !state.swallowed.remove(&code) {
                return false;
            }
            if let Some(session) = &mut state.session
                && session.key == Some(code)
                && session.outcome.is_none()
            {
                session.outcome = Some(CaptureOutcome::Key {
                    vk: code.code(),
                    key: keys::name(code).map(str::to_owned),
                });
            }
            return true;
        }
        if !state.focused {
            return false;
        }
        let Some(session) = state.session.as_mut().filter(|s| s.outcome.is_none()) else {
            return false;
        };
        if code == KeyCode::KEY_ESC {
            session.outcome = Some(CaptureOutcome::Cancelled);
        } else if session.key.is_none() {
            session.key = Some(code);
        }
        state.swallowed.insert(code);
        true
    }
}

impl KeyCaptureBackend for Capture {
    fn set_window_active(&self, active: bool) {
        let mut state = self.0.lock().unwrap();
        state.focused = active;
        if !active && let Some(session) = &mut state.session {
            session.outcome = Some(CaptureOutcome::Cancelled);
        }
    }

    fn start(&self) -> Result<CaptureSession, CaptureError> {
        let mut state = self.0.lock().unwrap();
        if !state.available || !state.focused {
            return Err(CaptureError::Unavailable);
        }
        if state.session.is_some() {
            return Err(CaptureError::Busy);
        }
        state.next = state.next.wrapping_add(1);
        let token = CaptureSession(state.next);
        state.session = Some(Session {
            token,
            key: None,
            outcome: None,
        });
        Ok(token)
    }

    fn poll(&self, token: CaptureSession) -> Option<CaptureOutcome> {
        let mut state = self.0.lock().unwrap();
        let session = state.session.as_mut().filter(|s| s.token == token)?;
        let outcome = session.outcome.take()?;
        state.session = None;
        Some(outcome)
    }

    fn cancel(&self, token: CaptureSession) {
        let mut state = self.0.lock().unwrap();
        if state.session.as_ref().is_some_and(|s| s.token == token) {
            state.session = None;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/infrastructure/linux_capture.rs"]
mod tests;
