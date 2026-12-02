# Running Mxchro on Linux

[Index](README.md) · [Implementation plan](linux-plan.md) · [Usage](usage.md) · [Data](data.md)

Mxchro uses `evdev` to read selected devices and `evdev::uinput` to create
a virtual keyboard and mouse. The GUI can open and edit macros even when the
input backend is unavailable. Use a local desktop session on logind's default
seat (`seat0`).

## Build and select devices

Install Rust, a C/C++ toolchain, Clang/libclang for the PoloDB RocksDB bindings,
and GPUI's Linux libraries (including `pkg-config`, Fontconfig, FreeType,
`libxkbcommon`, Wayland and the X11 client libraries). Use a desktop with a
working GPU driver. Package names vary by distribution.

Run from the repository root:

```sh
ls -l /dev/input/by-id/*-event-kbd /dev/input/by-id/*-event-mouse
MXCHRO_INPUT_DEVICES=/dev/input/by-id/YOUR-KEYBOARD-event-kbd cargo run --locked
```

Replace the example path with your device. `MXCHRO_INPUT_DEVICES` accepts one
or more paths separated by `:`, including a mouse event node if desired. Set
it in the shell or in `.env` beside `Cargo.toml`. Use stable `by-id` or
`by-path` links when available; the kernel can renumber `/dev/input/eventN`.
If any selected device disappears, input pauses until all selected devices
are available again. A key held on two devices releases when the last device
releases it.

The desktop user needs read access to the selected event nodes and access to
open `/dev/uinput` for output. Check these as the user running Mxchro:

```sh
test -r /dev/input/by-id/YOUR-KEYBOARD-event-kbd
test -r /dev/uinput && test -w /dev/uinput
```

If either check fails, use your distribution's device-access policy to grant
only the required access. Keep the GUI running as your usual user. A warning
appears when the selected input or output is unavailable or the session is inactive.
Mxchro pauses when logind reports the local session inactive or locked;
lock detection depends on the compositor reporting `LockedHint` to logind.

## First macro

Create a **Toggle** macro with trigger **F1** and this sequence:

1. Press **Left Super** (`win_left`).
2. Release **Left Super**.
3. Wait **1,000 ms**.

Save and enable the macro. One press of F1 starts it; a second stops it.
Autorepeat from holding F1 does not flip the toggle. Closing Mxchro cancels
running macros and releases the keys held on its virtual devices.

Original key and button events continue to reach the desktop. Mxchro's virtual
devices are excluded by identity, so its actions do not trigger its macros.
The two Windows-only options for blocking and injected input remain visible
as read-only saved preferences. Capture still needs the Mxchro window focused
and a press followed by release; the desktop can see the same events.

Key names describe physical locations, so characters depend on the target
keyboard layout. For older macros, use directional `left_shift`/`right_shift`
and `left_alt`/`right_alt` instead of `shift` or `alt`. Definitions with
unsupported trigger or action keys remain in storage and are listed in a
warning; no partial sequence is executed.

## Install the native binary locally

```sh
cargo build --locked --release
install -Dm755 target/release/mxchro "$HOME/.local/bin/mxchro"
install -Dm644 packaging/linux/mxchro.desktop "${XDG_DATA_HOME:-$HOME/.local/share}/applications/mxchro.desktop"
install -Dm644 assets/icon.svg "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/mxchro.svg"
```

The desktop launcher needs `mxchro` on its `PATH` and
`MXCHRO_INPUT_DEVICES` in the graphical session's environment. If you only
set the variable in a terminal, start `mxchro` from that terminal.

On Wayland, the desktop entry and icon associate with the `mxchro` app ID,
including when Mxchro runs through Cargo. On X11 the window also carries an
embedded icon. Both use the base `assets/icon.svg`.
