use super::{Capture, LinuxInput, keys, session::Session};
use crate::core::{
    managers::macro_manager::{MacroManager, ToggleTarget},
    ports::InputStatus,
};
use evdev::{EventSummary, KeyCode, SynchronizationCode, raw_stream::RawDevice};
use std::{
    collections::{HashMap, HashSet},
    env, fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    thread,
    time::{Duration, Instant},
};

struct Device {
    source: RawDevice,
    pressed: HashSet<KeyCode>,
}

#[derive(Default)]
struct Readers {
    devices: Vec<Device>,
    pressed: HashMap<KeyCode, usize>,
}

impl Readers {
    fn open(paths: &[PathBuf], seat: &str, input: &LinuxInput) -> io::Result<Self> {
        let mut readers = Self::default();
        let mut seen = HashSet::new();
        for path in paths {
            let file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(path)
                .map_err(|error| {
                    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
                })?;
            let metadata = file.metadata()?;
            if !metadata.file_type().is_char_device() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "expected an evdev node",
                ));
            }
            let id = metadata.rdev();
            if !seen.insert(id) {
                continue;
            }
            let number = format!("{}:{}", libc::major(id), libc::minor(id));
            let identity =
                fs::canonicalize(Path::new("/sys/dev/char").join(&number).join("device"))?;
            if input.output.lock().unwrap().owns(&identity) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "cannot listen to Mxchro's virtual devices",
                ));
            }
            let device_properties =
                fs::read_to_string(Path::new("/run/udev/data").join(format!("c{number}")));
            let device_seat = device_properties
                .as_deref()
                .unwrap_or("")
                .lines()
                .find_map(|line| line.strip_prefix("E:ID_SEAT="))
                .unwrap_or("seat0");
            if device_seat != seat {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "input device belongs to another seat",
                ));
            }
            let source = RawDevice::from_fd(file.into())?;
            if source
                .supported_keys()
                .is_none_or(|keys| keys.iter().next().is_none())
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "device has no keyboard or button events",
                ));
            }
            let pressed: HashSet<_> = source.get_key_state()?.iter().collect();
            for &code in &pressed {
                *readers.pressed.entry(keys::normalize(code)).or_default() += 1;
            }
            readers.devices.push(Device { source, pressed });
        }
        Ok(readers)
    }

    fn dispatch(
        &mut self,
        capture: &Capture,
        manager: &MacroManager,
        toggles: &SyncSender<ToggleTarget>,
    ) -> io::Result<()> {
        for device in &mut self.devices {
            let events: Vec<_> = match device.source.fetch_events() {
                Ok(events) => events.collect(),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            };
            if events.is_empty()
                || events.iter().any(|event| {
                    matches!(
                        event.destructure(),
                        EventSummary::Synchronization(_, SynchronizationCode::SYN_DROPPED, _)
                    )
                })
            {
                return Err(io::Error::other("evdev disconnected or dropped events"));
            }
            for event in events {
                let EventSummary::Key(_, code, value) = event.destructure() else {
                    continue;
                };
                let Some((code, pressed)) =
                    edge(&mut device.pressed, &mut self.pressed, code, value)
                else {
                    continue;
                };
                if capture.intercept(code, pressed) || keys::name(code).is_none() {
                    continue;
                }
                let result = manager.process_key_event(code.code(), pressed, !pressed, false);
                if let Some(target) = result.toggle_request
                    && toggles.try_send(target).is_err()
                {
                    log::warn!("Could not queue a Linux enable/disable hotkey");
                }
            }
        }
        Ok(())
    }
}

/// One logical down/up across all selected devices; repeats never change state.
fn edge(
    physical: &mut HashSet<KeyCode>,
    aggregate: &mut HashMap<KeyCode, usize>,
    code: KeyCode,
    value: i32,
) -> Option<(KeyCode, bool)> {
    let logical = keys::normalize(code);
    match value {
        1 if physical.insert(code) => {
            let count = aggregate.entry(logical).or_default();
            *count += 1;
            (*count == 1).then_some((logical, true))
        }
        0 if physical.remove(&code) => {
            let count = aggregate.get_mut(&logical)?;
            *count -= 1;
            if *count > 0 {
                return None;
            }
            aggregate.remove(&logical);
            Some((logical, false))
        }
        _ => None,
    }
}

pub(super) fn run(
    input: &LinuxInput,
    manager: &MacroManager,
    toggles: SyncSender<ToggleTarget>,
    stop: &AtomicBool,
) {
    let configured = env::var_os("MXCHRO_INPUT_DEVICES").unwrap_or_default();
    let paths: Vec<_> = env::split_paths(&configured)
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    if paths.is_empty() {
        input.report(InputStatus::NoDevices, None);
        return;
    }
    let mut session: Option<Session> = None;
    let mut seat = None;
    let mut next_session_check = Instant::now();
    let mut readers = None;
    while !stop.load(Ordering::Acquire) {
        let now = Instant::now();
        if now >= next_session_check {
            next_session_check = now + Duration::from_millis(250);
            let active = match &session {
                Some(session) => session.active_seat().map(|seat| seat.map(str::to_owned)),
                None => Session::connect().and_then(|connected| {
                    let active = connected.active_seat()?.map(str::to_owned);
                    session = Some(connected);
                    Ok(active)
                }),
            };
            match active {
                Ok(active) => seat = active,
                Err(error) => {
                    seat = None;
                    session = None;
                    input.report(InputStatus::SessionInactive, Some(&error));
                }
            }
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        let Some(active_seat) = &seat else {
            pause(input, manager, &mut readers);
            input.report(InputStatus::SessionInactive, None);
            thread::park_timeout(Duration::from_millis(250));
            continue;
        };
        let ready = input.output.lock().unwrap().ready;
        if !ready {
            if readers.is_some() {
                pause(input, manager, &mut readers);
                input.report(InputStatus::OutputUnavailable, None);
                thread::park_timeout(Duration::from_secs(1));
                continue;
            }
            let open_result = input.output.lock().unwrap().open();
            if let Err(error) = open_result {
                input.report(InputStatus::OutputUnavailable, Some(&error));
                thread::park_timeout(Duration::from_secs(1));
                continue;
            }
            match Readers::open(&paths, active_seat, input) {
                Ok(opened) => {
                    readers = Some(opened);
                    let mut output = input.output.lock().unwrap();
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    output.ready = true;
                    drop(output);
                    input.capture.set_available(true);
                    input.report(InputStatus::Ready, None);
                }
                Err(error) => {
                    input.report(InputStatus::DeviceUnavailable, Some(&error));
                    thread::park_timeout(Duration::from_secs(1));
                    continue;
                }
            }
        }
        if let Some(opened) = &mut readers
            && let Err(error) = opened.dispatch(&input.capture, manager, &toggles)
        {
            pause(input, manager, &mut readers);
            input.report(InputStatus::DeviceUnavailable, Some(&error));
            thread::park_timeout(Duration::from_secs(1));
            continue;
        }
        thread::park_timeout(Duration::from_millis(10));
    }
    pause(input, manager, &mut readers);
}

fn pause(input: &LinuxInput, manager: &MacroManager, readers: &mut Option<Readers>) {
    input.output.lock().unwrap().pause();
    input.capture.set_available(false);
    if readers.take().is_some() {
        manager.cancel_input();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/infrastructure/linux_reader.rs"]
mod tests;
