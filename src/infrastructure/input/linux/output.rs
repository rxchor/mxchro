use super::keys::{KEYS, is_mouse};
use evdev::{AttributeSet, KeyCode, KeyEvent, RelativeAxisCode, uinput::VirtualDevice};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Output {
    devices: Option<Devices>,
    owners: HeldKeys,
    pub ready: bool,
}

#[derive(Default)]
struct HeldKeys(HashMap<KeyCode, HashSet<u16>>);

impl HeldKeys {
    /// Return true only when the virtual device needs an edge.
    fn update(&mut self, owner: u16, key: KeyCode, press: bool) -> bool {
        if press {
            let owners = self.0.entry(key).or_default();
            let first = owners.is_empty();
            owners.insert(owner);
            first
        } else if let Some(owners) = self.0.get_mut(&key)
            && owners.remove(&owner)
            && owners.is_empty()
        {
            self.0.remove(&key);
            true
        } else {
            false
        }
    }
}

struct Devices {
    keyboard: VirtualDevice,
    mouse: VirtualDevice,
    identities: [PathBuf; 2],
}

impl Devices {
    fn open() -> io::Result<Self> {
        let mut keyboard_keys = AttributeSet::new();
        let mut mouse_keys = AttributeSet::new();
        for &(_, code) in KEYS {
            if is_mouse(code) {
                mouse_keys.insert(code);
            } else {
                keyboard_keys.insert(code);
            }
        }
        let mut axes = AttributeSet::new();
        axes.insert(RelativeAxisCode::REL_X);
        axes.insert(RelativeAxisCode::REL_Y);
        let mut keyboard = VirtualDevice::builder()?
            .name("Mxchro virtual keyboard")
            .with_keys(&keyboard_keys)?
            .build()?;
        let mut mouse = VirtualDevice::builder()?
            .name("Mxchro virtual mouse")
            .with_keys(&mouse_keys)?
            .with_relative_axes(&axes)?
            .build()?;
        let identities = [
            keyboard.get_syspath()?.canonicalize()?,
            mouse.get_syspath()?.canonicalize()?,
        ];
        Ok(Self {
            keyboard,
            mouse,
            identities,
        })
    }

    fn emit(&mut self, key: KeyCode, press: bool) -> io::Result<()> {
        let device = if is_mouse(key) {
            &mut self.mouse
        } else {
            &mut self.keyboard
        };
        device.emit(&[*KeyEvent::new(key, i32::from(press))])
    }
}

impl Output {
    pub fn open(&mut self) -> io::Result<()> {
        if self.devices.is_none() {
            self.devices = Some(Devices::open()?);
        }
        Ok(())
    }

    pub fn owns(&self, identity: &Path) -> bool {
        self.devices
            .as_ref()
            .is_some_and(|devices| devices.identities.iter().any(|path| path == identity))
    }

    pub fn emit(&mut self, owner: u16, key: KeyCode, press: bool) -> bool {
        if !self.ready {
            return false;
        }
        if self.owners.update(owner, key, press) {
            return self.write(key, press);
        }
        true
    }

    fn write(&mut self, key: KeyCode, press: bool) -> bool {
        let Some(devices) = self.devices.as_mut() else {
            return false;
        };
        if let Err(error) = devices.emit(key, press) {
            log::warn!("Linux macro output failed: {error}");
            // Destroy the devices even if writing a release is no longer possible.
            self.ready = false;
            self.devices = None;
            self.owners.0.clear();
            return false;
        }
        true
    }

    pub fn release(&mut self, owner: u16) {
        let keys: Vec<_> = self.owners.0.keys().copied().collect();
        for key in keys {
            if self.owners.update(owner, key, false) && !self.write(key, false) {
                break;
            }
        }
    }

    pub fn pause(&mut self) {
        self.ready = false;
        if let Some(devices) = &mut self.devices {
            for key in self.owners.0.keys() {
                let _ = devices.emit(*key, false);
            }
        }
        self.owners.0.clear();
        self.devices = None;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/infrastructure/linux_output.rs"]
mod tests;
