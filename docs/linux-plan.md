# Linux implementation and validation

[Index](README.md) · [Linux setup](linux.md) · [Architecture](architecture.md) · [Engine](engine.md)

The [architecture reorganization](architecture-reorganization-plan.md)
provides the `core/managers/`, `core/ports/`, `adapters/` and
`infrastructure/input/` boundaries used by the Linux backend. Windows and
Linux share GPUI-KIT, the macro engine and persistence.

## Implemented

- [x] Scope the Win32 dependencies and the `/VERBOSE:LIB` linker argument to
  their targets. Keep the existing Windows startup, resource and icon adapters.
- [x] Use XDG config/data defaults on Linux. Preserve storage overrides and
  schema. The original databases are never imported automatically.
- [x] Read explicitly selected keyboards and mice through evdev. Preserve
  press/release edges, ignore key repeats and aggregate matching keys across
  devices. Reopen selected devices on disconnect or `SYN_DROPPED` and start
  from the kernel's current key state without synthesizing triggers.
- [x] Write through separate virtual keyboard and mouse devices using uinput.
  Exclude Mxchro's output devices from the sources by sysfs identity. No
  `EVIOCGRAB` is needed for normal use: physical input reaches the desktop,
  and Mxchro output does not reactivate its macros.
- [x] Run Once/Hold/Toggle and enable/disable hotkeys on the existing engine.
  Cancel waits and release owned output keys when a sequence or input
  session ends. Pause input when logind reports the session inactive or locked;
  lock reporting is compositor-dependent.
- [x] Surface device/session status and preserve macros with unsupported keys
  without running partial sequences. Keep the saved Windows blocking and
  injected-input options read-only on Linux.
- [x] Capture keys and mouse buttons through the existing port, with focus,
  timeout, Escape and release handling. Captured input is withheld from the
  engine while the desktop still receives the original input.
- [x] Provide a local native install with a desktop entry and icon.

## Validation

- [x] Run `cargo check --locked --all-targets` and `cargo test --locked` on
  Linux. Tests cover mapping, repeat and multi-device state, capture, overlapping
  output ownership, cancellation, legacy mappings and XDG resolution.
- [x] Open and close the production window in native Wayland with temporary
  data, both without a selected input and with a missing selected node.
  The second check created both uinput devices and verified their teardown.
  No physical events were read and no keyboard or mouse events were emitted.
- [x] Run all 11 GPUI interaction and scroll fixtures with fake input. Run the
  focus-sensitive capture and drag fixtures in an isolated Wayland compositor.
- [ ] Manually validate with physical input in Wayland and native X11:
  Once/Hold/Toggle and enable hotkeys; F1 → Super press/release every second;
  mouse side buttons; reconnect, lock/unlock and closing during an active
  sequence. Use temporary data and a controlled session.
- [ ] Run the native Windows build and suite, including Win32-specific fixtures.

Sandbox packaging can be evaluated separately once the device-access model
has been validated on the target distributions.
