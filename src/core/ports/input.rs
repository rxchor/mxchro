/// The numeric key code is local to the backend (Win32 VK or Linux evdev).
pub trait InputBackend: Send + Sync {
    fn string_to_vk(&self, key: &str) -> Option<u16>;
    fn vk_to_string(&self, vk: &u16) -> Option<&str>;
    fn strings_vec(&self) -> Vec<String>;
    fn key_down(&self, vk: u16);
    fn key_up(&self, vk: u16);

    /// Return false to stop the sequence when the output device is unavailable.
    fn emit(&self, _owner: u16, key: u16, press: bool) -> bool {
        if press {
            self.key_down(key);
        } else {
            self.key_up(key);
        }
        true
    }

    fn release_output(&self, _owner: u16) {}

    /// Backends that own held keys can stop safely in the middle of a sequence.
    fn interruptible_sequences(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputStatus {
    Starting,
    NoDevices,
    SessionInactive,
    DeviceUnavailable,
    OutputUnavailable,
    Ready,
}
