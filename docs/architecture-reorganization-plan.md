# Architecture reorganization plan

[Index](README.md) · [Current architecture](architecture.md) · [UI behavior](ui.md) · [Linux plan](linux-plan.md)

## Goal and scope

Restore the navigation of the original project (`../mxchro-tauri`) on both
sides of the current Rust/GPUI-KIT application. Its React screens owned their
state and page-specific components; its Rust backend had recognizable
`core/managers`, `core/persistence`, `infrastructure/input` and `adapters`
directories. Use those names and responsibilities in the current crate's
`src/`. Start with the editor as the first UI slice, then reorganize the
backend separately so each set of changes can be reviewed and verified.

Preserve current behavior while moving ownership. Keep typed commands and
queries, DTOs, injected input/capture and repository contracts, data paths
and schema. Keep one Cargo crate, with native assembly in `src/bootstrap.rs`
and requests off the GPUI thread. There is no separate `src-tauri` project
or Tauri/React runtime in the target layout.

## Target ownership: UI

```text
src/view/ui/
  mxchro_app/          # Window composition, navigation and shared coordination
  pages/
    macro_editor/      # Editor draft, local events, forms and action sequence
    home/              # Macro list, filters and list-specific behavior
    settings/          # Preference controls, local save state and feedback
  components/          # Reusable controls and shared surfaces such as the sidebar
  collections/         # Shared name and hotkey drafts
```

The tree is a guide to ownership. Keep `mxchro_app/` split where that remains
useful. Use a retained GPUI entity where local state or subscriptions need a
stable lifetime; keep simple controlled components as `RenderOnce`. Use typed
events at the page boundary for requests and navigation. The root owns the
authoritative snapshot, outstanding application requests, cross-page capture
and confirmation, and window-wide theme and icon effects. Pages own their local
interactions and receive only the state they need. The sidebar, filter selection
and collection flows shared across screens need one owner throughout navigation.

## Target ownership: backend

```text
src/
  bootstrap.rs                         # Construct and connect native dependencies
  core/
    types.rs, validation.rs            # Shared values and pure rules
    managers/
      macro_manager.rs                 # Macro state and lifecycle
      macro_manager/                   # Fast input path and execution
      collection_manager.rs
      hotkeys.rs
    persistence/
      macro_repository.rs              # PoloDB/BSON implementation
      collection_repository.rs
      settings.rs, data_path.rs        # TOML preferences and shared path policy
    ports/                             # Injected input and repository contracts
    commands/, queries.rs, dto/        # Use cases and their typed API
  infrastructure/
    input/                             # OS hooks, mapping, capture and simulation
    window_icon.rs
  adapters/                            # In-process command/settings buses and workers
  view/                                # GPUI and user-facing error translation
```

In the previous tree, `domain/` supplied the core values and rules,
`application/engine/` supplied the managers, and
`infrastructure/persistence/` supplied the PoloDB implementation. The
reorganization relocates those pieces and keeps the existing dependency
direction: managers use repository and input contracts; concrete persistence
and native input implement those contracts; adapters invoke core use cases;
the UI talks to adapters through typed requests. The pure core modules do
not import concrete persistence just because it is a sibling directory.
Keep the existing non-GPUI contracts for capture and window icons.

## Work order and exit criteria

### 0. Establish the baseline

- [x] Read [UI behavior](ui.md), [engine contracts](engine.md),
  [persistence behavior](data.md) and the existing
  [native fixtures](../tests/native/README.md). Record the baseline checks and
  any unavailable checks on the target used for validation.
- [x] Trace editor open/save/cancel through `MxchroApp`, `MacroDraft` and
  `MacroEditorPage`, including capture completion and backend responses.
  Use the current GPUI behavior as the acceptance baseline.

### 1. Make the macro editor self-contained

- [x] Move `MacroDraft`, editor field errors and editor-only subscriptions
  and event handlers into `pages/macro_editor/`, alongside its existing forms,
  action list, layout and drag code. Leave shared error rendering reusable.
- [x] Keep local changes (selecting options, adding/removing/reordering actions
  and clearing errors) within the editor. Give the app well-scoped entry points
  for opening/replacing a draft, applying a capture result, updating the catalog
  and interaction locks, and handling save/cancel intents. Keep one owner of
  the draft and retain the same GPUI entities over refreshes.
- [x] Verify create/edit, collection defaults, press/release pairs and waits,
  legacy or grouped hotkey behavior, keyboard reorder, drag/drop and cancel,
  virtualization, disabled controls and inline validation. Check that removing
  an action changes the draft only until Save.
- [x] Verify that opening Settings retains the draft; selecting a sidebar list
  discards it without saving. A failed save keeps the draft; only the accepted
  save response closes it. Capture still respects focus, Escape, timeout,
  navigation, editor replacement and window closure.
- [x] Keep editor behavior traceable from its directory without following
  local form events through `MxchroApp`.

### 2. Bring Home and collection behavior together

- [x] Co-locate list rendering and grouping/filter logic
  in `pages/home/`. Keep the shared selection available to the sidebar and the
  editor, and keep sidebar and toolbar views of collection actions in sync.
- [x] Give shared collection interactions a clear owner: name popover, hotkey
  selector and their subscriptions. Preserve focus and drafts on refresh or
  rejection, accepted-response closing, cancellation and stale-target handling.
  Verify one hotkey autosave per user change and silent programmatic updates.
- [x] Verify All macros grouping, flat individual filters, empty and orphaned
  groups, fallback when the selected collection disappears, hotkey warnings,
  toggle feedback and delete confirmation with stale-target protection.

### 3. Co-locate Settings and finish the app shell

- [x] Move settings-only interactions, pending and error state beside
  `SettingsPage`. Keep preference persistence on its worker and keep global
  theme/logo effects and window-icon lifecycle coordinated by the app.
- [x] Verify live changes, write rejection/retry and return to the same editor
  draft. The Windows icon adapter stays in its existing location.
- [x] Review the remaining app modules for cross-page responsibilities and
  remove obsolete UI paths.

### 4. Restore the backend structure

- [x] Move pure types and validation into `core/`. Move the current engine
  into `core/managers/` with recognizable `macro_manager` and
  `collection_manager` modules. Keep hotkey indexing, the fast event path
  and per-macro execution separate where they already have distinct jobs.
- [x] Keep `Managers::new` receiving injected input and repositories. Preserve
  the `collections` → `macros` lock order, Once/Hold/Toggle behavior, injected
  event safeguards, enabled-state indexes and the bounded toggle queue. Do
  not move disk access, blocking sends or thread joins into the event path.
- [x] Move the concrete PoloDB repositories into `core/persistence/`; keep
  BSON documents private to them and repository traits in `core/ports/`.
  Group TOML settings and the shared path resolver with persistence while
  keeping their storage separate. Preserve document IDs, schema and reset
  policy, existing defaults and overrides, and transaction boundaries for
  collection operations. Do not migrate data during this move.
- [x] Co-locate typed commands, queries, projections and their errors in
  `core/`. Move the neutral parts of `view/backend/` (buses, messages and
  workers) into `adapters/`; leave error translation in `view/`. Keep
  commands and queries on the same ordered queue and settings on their
  existing worker. Verify the initial snapshot, edit query, completed
  response and unsolicited refresh still follow the same paths.
- [x] Keep the existing Windows adapters under `infrastructure/input/`
  and the constructor wiring in `bootstrap.rs`. This leaves a clear home
  for the future Linux adapter without introducing its platform changes
  in the architecture refactor.
- [x] Update imports, fixture paths and `tests/architecture.rs` in the same
  changes as the modules they cover. Replace its old blanket ban on
  `core`/`adapters` with checks for the new dependency direction. Retain
  checks for pure rules, DTO ownership and compact snapshots. Use fake
  ports and temporary storage to verify that managers still work without
  opening a real database or installing hooks.

## Definition of done before Linux input work

- [x] Preserve request ordering, pending/disabled behavior, and error routing.
  Unsolicited snapshots must not complete requests or trigger save feedback.
  Preserve backend disconnect handling and avoid duplicate requests or
  notifications. Keep deletion confirmation and capture session lifetimes
  independent from render rebuilds.
- [x] Verify backend parity with the existing engine, worker, application and
  persistence tests: create/edit/delete, collection state changes and
  detaching macros, legacy hotkeys, injected events and shutdown. Confirm
  the refactor needs no production data conversion.
- [x] Update `architecture.md`, `ui.md`, `engine.md`, `data.md` and the Linux
  plan with paths that actually shipped. From the tree it should be clear
  where to edit a screen, change macro execution, modify a repository,
  handle a request, or add a platform input adapter.
- [x] Confirm that the native Linux build remains blocked independently of the
  reorganization. Platform build changes are tracked in the
  [Linux plan](linux-plan.md#1-build-and-open-the-ui-on-linux).
- [ ] Run `cargo check --locked --all-targets`, `cargo test --locked` and
  the Windows-specific pixel and icon checks on Windows.

## Validation results

- `cargo fmt --check` passes in the checkout. The direct Linux build still
  reaches the existing MSVC `/VERBOSE:LIB` flag.
- In a temporary Linux copy with Win32 assembly disabled, `cargo check
  --locked --all-targets` and 73 unit/integration/architecture tests passed.
- GPUI fixtures passed with fake input and temporary data: `checkbox_ui`,
  `hotkey_rules_ui`, `collection_hotkey_ui`, `collection_name_ui`,
  `confirm_dialog_ui`, `notifications_ui`, `input_capture_ui` and
  `scroll_profile`. `sidebar_navigation_ui`, `settings_ui` and
  `toggle_feedback_ui` also passed their behavior checks with the Win32
  screenshot and icon assertions omitted in that temporary copy.
