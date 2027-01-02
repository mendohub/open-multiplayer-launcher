# AGENTS.md — Development Guide for the open.mp Launcher Fork

## 1. Purpose and scope

This repository is a fork of the open.mp launcher. Your responsibility is to modify, maintain, and extend the existing code without reducing its stability or breaking existing functionality.

This file contains **permanent working rules**, technical conventions, and safety boundaries. It is **not a product specification or a list of future features**. Do not invent or anticipate features, redesigns, names, branding, or product decisions that the user has not requested. Specific changes must be provided in the task, issue, or corresponding specification document.

The fork may diverge from the upstream repository. Before applying a rule to a path, dependency, or implementation, verify that it still exists in the current checkout.

### Where to find everything

`docs/dev/` explains the code. Open only the page that the task needs:

| Page | For |
|---|---|
| [docs/dev/README.md](./docs/dev/README.md) | **Start here.** Which file to open for each task |
| [docs/dev/status.md](./docs/dev/status.md) | State of the project, versions, how the owner works, what is not tested and what is open |
| [docs/dev/recipes.md](./docs/dev/recipes.md) | Typical changes, step by step |
| [docs/dev/architecture.md](./docs/dev/architecture.md) | How the parts work together: threads, state, flows |
| [docs/dev/modules.md](./docs/dev/modules.md) | What each Rust file does, and functions to reuse |
| [docs/dev/interface.md](./docs/dev/interface.md) | Slint: files, components, colors, dialogs, tabs |
| [docs/dev/data.md](./docs/dev/data.md) | Files, formats, registry, command line, network |
| [docs/dev/game.md](./docs/dev/game.md) | The code of GTA: what is changed in its memory, and gta-reversed as reference |
| [docs/dev/testing.md](./docs/dev/testing.md) | Building and testing, also in the real window and for Windows 7 |
| [docs/dev/pitfalls.md](./docs/dev/pitfalls.md) | Known mistakes, and decisions already made |
| [docs/publicar.md](./docs/publicar.md) | Publishing versions and mods (Spanish) |

Keep them true: a change that makes one of them wrong includes its correction. `native/tests/docs.rs` checks that the files, names and links in them exist, and that every source file is in `modules.md` or `interface.md`.

## 2. Known architecture

The launcher is a single native executable, portable and without an installer or a webview:

- **Language:** Rust (stable), in the `native/` crate.
- **Interface:** Slint, with the winit backend and the software renderer.
- **Target:** `i686-win7-windows-msvc` for the builds that are distributed, so they also run in Windows 7, and `i686-pc-windows-msvc` for tests and development. Both with the C runtime linked statically.

Known main areas:

- `native/src/main.rs`: state, server list and window. Every other module has a comment at the top that says what it does, and all of them are in [docs/dev/modules.md](./docs/dev/modules.md).
- `native/src/texts.rs`: texts in every language.
- `native/ui/`: interface (`main.slint`, `dialogs.slint`, `common.slint`), icons and fonts.
- `native/vendor/i-slint-renderer-software`: copy of the Slint renderer with patches marked `samp-launcher patch`. Keep its licenses, and update it together with Slint.
- `native/vendor/windows-link`: copy of the crate that asks Windows for functions, with patches marked the same way so nothing that Windows 7 lacks is needed to open the launcher. A function that only exists since Windows 8 has to be looked for with `GetProcAddress`, with an alternative.

The previous launcher (Tauri 1, React) is only in the upstream repository. Confirm actual paths with targeted searches before editing.

## 3. Main rule: investigate only what is necessary

Context capacity and model calls are limited resources. Work precisely:

1. Read the task first and determine what behavior must change and what must remain unchanged.
2. Check `git status --short` before editing. Never overwrite the user's pre-existing changes.
3. Inspect `native/Cargo.toml`, configuration files, and only the files related to the task.
4. Trace the affected flow end to end when appropriate: Slint callback → Rust handler → state or thread → interface properties.
5. Use targeted searches (`rg`, `git grep`) with relevant function names, commands, components, or strings. Do not read entire directories or large files without a concrete reason.
6. Do not reread, summarize, or explain content that is already available in the session context.
7. Do not explore the full Git history, dependencies, or architecture unless the task requires it.
8. Do not use subagents or split a task into multiple parallel investigations unless the user requests it or there is a clear technical need.

If a task is sufficiently defined, implement it directly. If a missing detail genuinely prevents a correct implementation, ask only for that detail; do not turn a scoped change into a general audit.

## 4. Protect existing behavior

This launcher is not an ordinary web application. It interacts with GTA San Andreas, SA-MP/open.mp clients, and operating-system functionality. Treat the following areas as sensitive:

- Detection of GTA San Andreas / SA-MP installations and paths.
- Game preparation, validation, and launching.
- DLL injection and loading of components.
- Command-line arguments and privileged execution.
- `samp://` and `omp://` deep links and their registration in Windows.
- Communication between two open launchers (named pipe).
- Server queries and hostname resolution.
- File management and extraction, updates, and client caches.
- Windows-specific behavior and Wine compatibility, where present in the fork.

Before modifying any of these areas, locate their consumers and direct dependencies. Preserve existing contracts — command-line arguments, `omp-launcher.json`, favorite files, links, and observable behavior — unless the task explicitly requests a change.

Do not remove a compatibility path, command, module, or validation merely because it appears unnecessary. First check what uses it.

## 5. Interface: Slint

- Follow the patterns and components already used by the project: `common.slint` has the shared ones, and new windows over the launcher use `Modal`.
- Keep the logic in Rust. The `.slint` files only have layout, look, and simple interface state.
- The software renderer scales images without smoothing: icons need square view boxes and whole pixel sizes.
- Text is smoothed in gray, never with colored edges (ClearType).
- Clean up timers and avoid work while the window is minimized: low memory and CPU use is a goal of the project.
- `README.md` (Spanish, the default) and `README.en.md` (English) have the same content: update both. Their images are in `docs/images/`, one folder per language.
- Both must keep the `#MadeWithSlint` badge. The royalty-free license of Slint requires it on a public webpage, easy to find, from the moment the launcher is distributed. Without that page, `AboutSlint` has to go back to the About screen.
- Do not add dependencies for tasks that can be handled clearly with the existing tools.
- Preserve the naming, formatting, and file structure used by the file you are modifying.

## 6. Rust

- Do not change major versions of Slint or of other dependencies on your own initiative.
- Keep a clear separation between the interface handlers, business logic, validation, and operating-system access, following the existing modules.
- Validate everything that comes from the user, files, links, the command line, or servers: paths, arguments, filenames, addresses, and texts.
- Propagate errors in a controlled way. Avoid `unwrap()` / `expect()` in paths that may receive external input or access disk, network, or system processes; use the existing error-handling pattern where possible.
- Never block the UI thread: network, dialogs, and processes go in their own thread and come back with `with_ui`. Do not keep `State` borrowed while calling something that may borrow it again.
- Encapsulate and document `unsafe` code; do not expand its use unnecessarily, and verify preconditions and the lifetime of pointers/handles.

## 7. Windows, portability, and compatibility

The executable is 32-bit Windows x86 because it has to load SA-MP in the game. Do not change the architecture, target, data folder, or link registration without an explicit request and a compatibility assessment.

The launcher must stay 100% portable: everything it needs is inside the executable or is downloaded next to it. Do not add an installer, and do not write to the registry or to other folders without the user asking for it in the launcher. The exception is the model cache value that SA-MP needs.

## 8. Security and data handling

- Never include tokens, passwords, private keys, credentials, or personal data in code, logs, commits, or responses.
- Do not disable validations to make an operation work.
- Treat filenames, paths, arguments, server data, and network responses as untrusted input.
- Avoid concatenating paths or system commands with external data. Use path and process APIs with separate arguments, and validate values before using them.
- Do not download or execute binaries, scripts, or updates without verifying the existing trust flow.
- Do not expand registry or filesystem access beyond what is strictly necessary.
- Updates and mods only come from the repositories in `native/src/github.rs` (the ones of this fork, and the ones of the authors that are listed there), never from the ones of open.mp, and are only used if their SHA-256 matches. They stay optional: automatic updates are off by default. The only exception is a mod from a file that the user chooses in their computer (`own_mods.rs`): nobody has checked it, so the launcher says so, and it can never replace `gta_sa.exe` or `samp.dll`.
- Do not log server passwords, sensitive arguments, or private content.

## 9. Small, maintainable changes

- Implement the smallest change that fully satisfies the requirement.
- Do not refactor code unrelated to the task, rename modules for aesthetic reasons, or reformat entire files unnecessarily.
- Do not replace entire files to change a few lines.
- Reuse existing functions and components when appropriate.
- Avoid generic abstractions, extra layers, or complex patterns for a single straightforward case.
- Do not change public interfaces or shared internal contracts without searching for all their usages.
- Do not update packages, lockfiles, toolchains, or transitive versions as a side effect of a functional task.
- If a new dependency is essential, explain why the existing dependencies are insufficient and keep the change limited.
- Preserve `LICENSE`, copyright notices, and attributions from the original project. Keep its name, logos, and icons too: `LICENSE` only allows distributing modified versions with them. Do not claim that the fork is the official project.

## 10. Internationalization

Every text is in `native/src/texts.rs`, and is declared in the `Texts` struct of `native/ui/common.slint`.

- Do not hardcode user-facing text in the interface or in the Rust code.
- Every new user-facing text (labels, buttons, descriptions, notifications, error messages, etc.) must be written in the three languages of this fork: English (`en`), Español (`es`) and Português (`pt`). It does not compile if one is missing.
- Do not translate or rename internal keys; translate only their values.

## 11. Commands and validation

From `native/`, adding `--target i686-pc-windows-msvc` to `check`, `test` and `run`, because the launcher is 32-bit:

- `cargo check`: fastest way to check a change, in Rust or in the interface.
- `cargo test`: tests, and the check of the documentation. `-- --ignored NAME` runs one of those that need the internet or this computer: see [docs/dev/testing.md](./docs/dev/testing.md).
- `cargo run`: builds and opens the launcher.
- `cargo fmt`: formats the code.

Do not run every build variant as a routine. Choose the smallest check that provides sufficient evidence. Do not repeat a command if no relevant changes have occurred since its last run. Look at changes of the interface in the real window.

The project owner manually runs `build.bat` after each completed request. That script makes the release build and leaves it in `portable/omp-launcher.exe`. Agents do not need to run it as routine validation; still run the smallest relevant check for the change when possible.

If you cannot run a test because a toolchain, target, SDK, runtime, or system dependency is missing, state that explicitly. Never claim that something builds or works unless you have verified it.

## 12. Required workflow

For every task:

1. **Scope:** identify the requested behavior, its constraints, and the files likely involved.
2. **Check:** inspect Git status and review only the code needed to understand the current implementation.
3. **Trace:** follow direct calls and dependencies to avoid changing only one side of a contract.
4. **Modify:** make a small, coherent diff limited to the objective.
5. **Verify:** run one or a few relevant checks and review the final diff.
6. **Report:** summarize what changed, which files were touched, what validation was run, and what remains unverified.

Do not delete, revert, or overwrite the user's changes. Do not run `git reset`, `git checkout --`, `git clean`, commits, pushes, or destructive operations unless the user explicitly requests them.

## 13. Response format

Responses to the user must be concise, technical, and written in the language used by the user. Avoid narrating every action or dumping large sections of files.

When completing a task, report only:

- what behavior was changed;
- the main files affected;
- which tests or commands were run and their results;
- any limitations, risks, or pending checks, if applicable.

Do not present incomplete work as finished. Clearly distinguish between implemented changes, tested changes, and changes that still require validation.
