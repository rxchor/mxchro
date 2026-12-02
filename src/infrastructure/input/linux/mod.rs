mod capture;
mod keys;
mod output;
mod reader;
mod session;

use self::{capture::Capture, output::Output};
use crate::core::{
    managers::macro_manager::MacroManager,
    ports::{InputBackend, InputStatus, KeyCaptureBackend},
};
use evdev::KeyCode;
use std::{
    fmt::Display,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
};

pub struct LinuxInput {
    capture: Arc<Capture>,
    output: Mutex<Output>,
    status: Arc<Mutex<InputStatus>>,
}

impl LinuxInput {
    pub fn new() -> Self {
        Self {
            capture: Arc::new(Capture::default()),
            output: Mutex::new(Output::default()),
            status: Arc::new(Mutex::new(InputStatus::Starting)),
        }
    }

    pub fn capture(&self) -> Arc<dyn KeyCaptureBackend> {
        self.capture.clone()
    }

    pub fn status(&self) -> Arc<Mutex<InputStatus>> {
        self.status.clone()
    }

    fn report(&self, status: InputStatus, error: Option<&dyn Display>) {
        {
            let mut current = self.status.lock().unwrap();
            if *current == status {
                return;
            }
            *current = status;
        }
        if let Some(error) = error {
            log::warn!("Linux input unavailable: {error}");
        }
        if status == InputStatus::Ready {
            log::info!("Linux input ready (passive evdev)");
        }
    }

    pub fn start(
        self: Arc<Self>,
        manager: Arc<MacroManager>,
        on_toggle: impl Fn() + Send + 'static,
    ) -> Runtime {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, receive) = mpsc::sync_channel(64);
        let toggle_stop = Arc::clone(&stop);
        let toggle_manager = Arc::clone(&manager);
        let toggle_input = Arc::clone(&self);
        let toggle = thread::spawn(move || {
            while let Ok(target) = receive.recv() {
                if toggle_stop.load(Ordering::Acquire) {
                    break;
                }
                let ready = toggle_input.output.lock().unwrap().ready;
                if ready && toggle_manager.apply_toggle(target).is_some() {
                    on_toggle();
                }
            }
        });
        let reader_stop = Arc::clone(&stop);
        let reader_input = Arc::clone(&self);
        let reader =
            thread::spawn(move || reader::run(&reader_input, &manager, send, &reader_stop));
        Runtime {
            input: self,
            stop,
            reader: Some(reader),
            toggle: Some(toggle),
        }
    }
}

impl Default for LinuxInput {
    fn default() -> Self {
        Self::new()
    }
}

impl InputBackend for LinuxInput {
    fn string_to_vk(&self, key: &str) -> Option<u16> {
        keys::KEYS
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, code)| code.code())
    }

    fn vk_to_string(&self, vk: &u16) -> Option<&str> {
        keys::name(KeyCode::new(*vk))
    }

    fn strings_vec(&self) -> Vec<String> {
        keys::KEYS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn key_down(&self, vk: u16) {
        self.emit(u16::MAX, vk, true);
    }

    fn key_up(&self, vk: u16) {
        self.emit(u16::MAX, vk, false);
    }

    fn emit(&self, owner: u16, key: u16, press: bool) -> bool {
        self.output
            .lock()
            .unwrap()
            .emit(owner, KeyCode::new(key), press)
    }

    fn release_output(&self, owner: u16) {
        self.output.lock().unwrap().release(owner);
    }

    fn interruptible_sequences(&self) -> bool {
        true
    }
}

pub struct Runtime {
    input: Arc<LinuxInput>,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
    toggle: Option<JoinHandle<()>>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.input.output.lock().unwrap().pause();
        if let Some(reader) = self.reader.take() {
            reader.thread().unpark();
            let _ = reader.join();
        }
        if let Some(toggle) = self.toggle.take() {
            let _ = toggle.join();
        }
    }
}
