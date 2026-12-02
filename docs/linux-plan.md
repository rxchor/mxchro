# Linux implementation plan

[Index](README.md) · [Architecture](architecture.md) · [Engine](engine.md) · [Data](data.md)

The [architecture reorganization](architecture-reorganization-plan.md)
provides the `core/managers/`, `core/ports/`, `adapters/` and
`infrastructure/input/` boundaries used by this plan.

Use the existing GPUI-KIT application and macro engine on Windows and Linux.
On Linux, use `evdev` to read `/dev/input/event*` and `evdev::uinput` to emit
events through virtual devices. The input path is below X11 and Wayland, but
desktop acceptance still depends on device permissions, seat and compositor.
Validate native Wayland first and X11 before claiming support for both.

## 1. Build and open the UI on Linux

- Scope `/VERBOSE:LIB` in `.cargo/config.toml` to MSVC; put Win32 dependencies
  and concrete input/icon adapters behind target configuration. Keep native
  composition in `src/bootstrap.rs`. `build.rs` already skips ICO generation
  for non-Windows targets; preserve the Windows resource and installer.
- Build the existing GPUI-KIT 0.10.0 stack first. Its locked GPUI platform
  dependency enables Wayland and X11. Verify actual window startup and document
  the native build dependencies for GPUI and PoloDB/RocksDB. Gate Windows-only
  assertions and helpers such as the icon checks in `settings_ui`; keep
  portable fixtures available on Linux. Use the existing optional window-icon
  port without an adapter until Linux desktop integration is added.
- Set Linux defaults to `$XDG_CONFIG_HOME/mxchro-native/settings.toml` and
  `$XDG_DATA_HOME/mxchro-native/macros.polodb/`, with `~/.config` and
  `~/.local/share` as the respective XDG defaults. Preserve Windows defaults,
  both path overrides and the database schema in `src/core/persistence/`.
  Do not automatically open or migrate an existing Windows or legacy
  working-directory database.
- Exit criterion: Linux builds with `cargo check --locked --all-targets` and
  opens and closes a GPUI window with temporary data and input unavailable;
  the Windows test suite still passes.

Baseline on this checkout: `cargo check --locked --all-targets` fails on Linux
because the linker receives `/VERBOSE:LIB`. With `RUSTFLAGS=''`, the next
observed error is in `windows-future` 0.3.2, pulled in by Mxchro's unconditional
`windows` dependency. These checks do not establish that the remaining
dependency graph builds or that the UI starts.

## 2. First working Linux backend: listen and emit

- Split the concrete adapters under `src/infrastructure/input/` by platform.
  Keep the existing `InputBackend` and `KeyCaptureBackend` seams in
  `src/core/ports/`. The Linux reader calls `MacroManager::process_key_event`;
  send enable/disable requests to a bounded queue as the Windows hook does.
  Keep CRUD and simulation off
  the reader and GPUI threads; reuse the existing Once/Hold/Toggle workers.
- Treat the `u16` at the port boundary as a backend-local code; use evdev codes
  on Linux and keep Win32 VKs on Windows. Map the existing persisted names,
  e.g. `win_left` → `KEY_LEFTMETA`, and display Super/Meta as a Linux label.
  Specify physical-key behavior for layout-dependent keys, and map generic
  modifier aliases explicitly. Start with a tested keyboard subset. Preserve
  unrecognized configurations and show why they cannot run: currently
  `load_macros` in `src/core/managers/macro_manager.rs` omits unknown triggers
  and `build_actions` silently skips unknown action keys, which could execute
  only part of a sequence.
- Start with an explicitly selected keyboard using a stable device path where
  available. Read press and release; do not treat evdev repeat (`2`) as a new
  trigger. Track pressed state to avoid stuck Hold macros after device loss or
  `SYN_DROPPED`. Before expanding to multiple devices, define how two keyboards
  holding the same key are aggregated; discover and reopen devices on hotplug.
- Serialize output through one owner of the virtual keyboard and exclude that
  device from the reader using its actual device identity. In the first
  version, observe only selected devices and do not route virtual output back
  to the engine. Report that this does not reproduce Windows' optional
  injected-input behavior; evdev has no per-event equivalent of
  `LLKHF_INJECTED` or `LLMHF_INJECTED`.
- Make waits interruptible and define ownership of emitted key-downs across
  concurrent macros. Release outstanding keys on cancellation, device loss
  and shutdown without releasing keys still owned by another macro. Surface
  output failures: the existing `key_down`/`key_up` port methods return `()`.
  Missing permissions or unavailable devices should leave the editor usable
  with a visible status. Run the GUI unprivileged; document explicit access
  to the selected input nodes and `/dev/uinput`. Define how the backend
  pauses on session lock or seat deactivation and releases its output;
  raw device access does not enforce that boundary. Do not log keystrokes.
- Exit criterion: Once, Hold, Toggle and enable/disable hotkeys work with the
  focused app elsewhere. Reproduce `toggle_win` as a Toggle macro triggered
  by F1 with `win_left` press, release and a 1,000 ms wait. Closing the app
  during a wait or after a press leaves no stuck key.

## 3. Capture, mouse and optional original-event blocking

- Add keyboard capture through the existing token-based port. Use GPUI
  activation to cancel on focus loss; retain Escape, timeout and release before
  accepting a key. Intercept before the macro engine and preserve releases
  needed by active Hold macros. In passive mode the OS still receives captured
  events. Add mouse buttons separately, including tests for side-button
  mappings across devices.
- Expose passive mode's limits in the UI: `block_original_event` and
  suppression of enable/disable hotkeys cannot take effect. Preserve saved
  preferences and show when blocking is unavailable, including for macros
  loaded from storage.
- If blocking parity is required, make it opt-in per device. `EVIOCGRAB` is
  exclusive for an entire device, so the adapter must relay all unblocked
  events to a separate virtual counterpart. Begin with a keyboard on an
  isolated test session. Keep each press, repeat and release on the same
  suppression path, even if a hotkey disables its own macro or capture ends.
  Preserve synchronization and relevant device capabilities. Release the grab
  on shutdown or relay failure. Extend to mice only after movement, wheel and
  button passthrough are verified. Evaluate injected-event routing separately
  from blocking; never classify relayed physical events as new triggers.

## 4. Validation and distribution

- Run the existing fake-backed application and architecture tests on both
  platforms. Add adapter tests for mapping, repeats, lost events, unplug,
  permission denial, self-trigger prevention, paired suppression and
  overlapping or cancelled macro sequences. Use exclusive temporary data.
- Validate in real Wayland and X11 sessions, keeping XWayland distinct from
  native X11. Include focus changes, lock/inactive sessions, layout changes,
  device reconnect and shutdown. Use an isolated environment for tests that
  inject or grab real input.
- Start distribution with a native binary and desktop entry/static icon.
  Document permissions for supported distributions. Defer sandbox packages
  until the access model for evdev/uinput has been validated.
