# Architecture and code map

[Index](README.md) · [Engine](engine.md) · [UI](ui.md) · [Data](data.md)

## Modular monolith boundaries

One native application, process, executable and Cargo project. Do not introduce
microservices, multiple crates, empty layers or interfaces without a real
responsibility. The UI shares Rust types: it does not need JSON, TypeScript DTOs,
camelCase conversion, invoke services or Tauri events. Serde remains for persistence.

```text
view → adapters → core commands, queries and managers
infrastructure / core::persistence → core ports
bootstrap assembles the implementations; managers receive the ports
```

- `core/types.rs` and `core/validation.rs`: entities, values and pure rules.
  No GPUI, native input, persistence or I/O.
- `core/managers/`: macro and collection coordination, the fast input path,
  hotkey indexes and execution. Constructors receive input and repository ports.
- `core/commands/`, `core/queries.rs`, `core/dto/`: typed use cases and
  projections. These and the managers do not import concrete persistence,
  adapters, native input or the view.
- `core/ports/`: contracts implemented by persistence, infrastructure or fakes.
- `core/persistence/`: PoloDB repositories, TOML settings and data-path policy.
  Only persistence implementations know about PoloDB, BSON and transactions.
- `infrastructure/`: native input, simulation, capture and window icons.
- `adapters/`: ordered in-process request/update channels and workers.
- `view/`: presentation, page-local state and window coordination. No concrete
  infrastructure or manager imports. Errors are translated here.
- `bootstrap.rs`: assembles persistence, managers, channels, hooks, workers and
  the window; `main.rs` delegates. Keep disk access and assembly off the GPUI thread.
- Separate CRUD, lightweight input processing and engine execution. Organize
  backend/home/editor/selector handlers without moving logic into rendering.
- Pages own local state and handling alongside their forms and controls. Shared
  controls receive typed callbacks. `MxchroApp` owns navigation, snapshots and
  outstanding requests, plus capture/confirmations and other window-wide effects.
  Pages and controls do not import `MxchroApp`, managers or transport.
- Preserve schema, paths, reset policy, locks, command ordering, transactions and
  engine semantics when refactoring.

## Structure

```text
src/
  main.rs                         Delegated startup
  bootstrap.rs                    Native dependency assembly
  lib.rs                          Exports
  core/
    types.rs                      Macro, Action, Mode, Collection
    validation.rs                 Pure rules and errors
    commands/                     Dispatch and macro/collection use cases
    dto/                          Summaries, editing details and save input
    ports/                        Input/repository contracts
    managers/
      macro_manager.rs            State and CRUD
      macro_manager/input.rs      Lightweight input path
      macro_manager/execution.rs  Persistent thread and execution
      collection_manager.rs       Collection coordination
      hotkeys.rs                  Hotkey validation and indexes
    persistence/                  PoloDB repositories, TOML preferences and paths
    error.rs                      CommandError, no presentation text
    queries.rs                    Snapshot and editing query
    request.rs                    Command/Query in one ordered queue
  infrastructure/
    input/                        Windows mapper, hooks, capture and simulation
    window_icon.rs                Window icon adapter
  adapters/                       Channels and background workers
  view/
    error.rs                      User-facing error translation
    assets.rs                     GPUI-KIT resources and icons
    i18n.rs                       Language, text and helpers
    theme.rs                      Palettes and logo colors
    ui/
      mxchro_app/                 Composition and responsibility-specific handlers
      collections/                Drafts shared by sidebar and collection toolbar
      components/                 Reusable controls and typed events
      pages/home/                 Macro list, grouping and filter
      pages/macro_editor/         Draft, retained editor session, forms and actions
      pages/settings/             Preferences view and local save state
```

## Types and responsibilities

| Name | Responsibility |
| --- | --- |
| Entity | `Macro`, `Action`, `Mode`, `Collection` in the domain |
| Document | Persisted BSON with `_id`, private to its repository |
| DTO | Rust projection in `core/dto/`, not a BSON document |
| Manager / Repository | Business coordination / storage access |
| Command / CommandOutcome | Use-case request and result |
| CommandError | Typed error, translated in `view/error.rs` |
| Snapshot / Update | Core projection / adapter publication |
| Draft / Filter | Editable state and UI selection |

Rust types use `PascalCase`; files, functions and fields use `snake_case`.
Projections are named `*DTO`, never `*View`. `Action` and `Mode` remain shared
domain values, without per-layer copies.

## Reading, editing and saving

`Snapshot` contains `MacroDTO` and `CollectionDTO` summaries. Cards and filters
do not receive full entities or sequences: `MacroDTO` carries `actions_count`.

Edit queues `Query::EditMacro(id)`; the worker returns `MacroEditDTO` and only
then is a draft created. The UI saves with `SaveMacroDTO` and preserves `old_key`
to allow changing the trigger. The application converts and validates the input.

`MxchroApp → CommandBus → adapters::worker → core::commands → use cases`
in `commands/macros.rs` and `commands/collections.rs`. Synchronous use cases
validate preconditions, coordinate managers and return typed errors, without GPUI,
infrastructure or i18n. Never invoke them from rendering or hooks.

`core/queries.rs` prepares snapshots without knowing channels or presentation.
`adapters/worker.rs` executes ordered requests without assembling dependencies.
`bootstrap.rs` wires everything together. The edit query shares the command queue;
a missing macro produces an error, not a synchronous GPUI-to-engine query.

`CommandOutcome::MacroSaved` is published only after an accepted save. The UI
requires a completed response and `saved` to close the editor. Unsolicited
snapshots neither confirm success nor release `pending`: [concurrency](engine.md).
When an inherited manager returns `false`, the use case retains a generic failure;
moving layers does not fix hidden persistence errors.

## Where to make changes

| Change | Main location |
| --- | --- |
| Pure rules | `src/core/types.rs`, `src/core/validation.rs` |
| Macros / collections | `src/core/managers/` |
| Contracts | `src/core/ports/` |
| Keys / hooks / simulation | `src/infrastructure/input/mapper.rs`, `hook.rs`, `simulator.rs` |
| Use cases / queries / DTOs | `src/core/commands/`, `src/core/queries.rs`, `src/core/dto/` |
| Transport / visible errors | `src/adapters/`, `src/view/error.rs` |
| Persistence | `src/core/persistence/` |
| Window coordination / shared collection state | `src/view/ui/mxchro_app/`, `src/view/ui/collections/` |
| Controls / pages / state | `src/view/ui/components/`, `pages/`, `state/` |
| Theme / language | `src/view/theme.rs`, `i18n.rs`, `locales/en.yml` |
| Startup / EXE icon | `src/bootstrap.rs`, `src/main.rs`, `assets/icon.svg`, `build.rs` |

Keep architecture tests against reverse dependencies and DTO regressions.
Test suite structure and boundaries are described under [development](development.md).
