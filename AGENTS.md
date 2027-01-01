# AGENTS.md

This file provides guidance to AI coding agents and contributors working in this repository.

## Project Overview

**CheMol** (`app/Cargo.toml`, package `chemol` v0.1.0, Rust edition 2021) is a native desktop chemical structure and reaction-scheme editor built with **Rust** and **egui / eframe (`0.31`)**.

It is aimed mainly at research use. Its workflow is inspired by classic desktop structure editors such as ChemSketch. Main features:
- Multi-palette Light/Dark UI themes (`app/src/theme.rs`)
- Journal/publisher document style presets & live WYSIWYG previews (`app/src/model.rs`, `app/src/render.rs`)
- Multi-page documents, undo/redo history, 2D clean & 3D coordinate optimization (`app/src/chemistry.rs`)
- Scientific format I/O: native JSON (`.chemol.json`, plus backward-compatible `.molsketch.json` import), SMILES (`.smi`), MDL MOL V2000 (`.mol`), SDF (`.sdf`), XYZ (`.xyz`) (`app/src/formats.rs`); figures as SVG, PDF and PNG (`app/src/export/`)

## Repository Structure

- `app/` — The Rust application crate (all active source code lives here).
  - `app/Cargo.toml` — Dependencies: `eframe 0.31`, `egui 0.31`, `serde` + `serde_json`, `image 0.25` (PNG only). Crate name: `chemol`.
  - `app/src/main.rs` — Entry point, CLI flag parsing (`--screenshot`, `--theme`, `--open-theme-picker`, `--open-style-settings`), and `eframe` viewport setup.
  - `app/src/model.rs` — Core data model: `Document`, `Page`, `Atom`, `Bond`, `ReactionArrow`, `ReactionPlus`, `PolymerBracket`, `DrawObject`, `StructureStyle`, `PublisherGuideline`, `DisplayPreferences`.
  - `app/src/nomenclature.rs` — Offline IUPAC nomenclature adapter (`generate_iupac_name`, `generate_iupac_name_for_page`) wrapping `chematic-chem` / `chematic-iupac` `1.3.16` (`MIT OR Apache-2.0`), with explicit validation and `cargo test nomenclature` unit tests.
  - `app/src/elements.rs` — Periodic table (`ElementInfo`, `ElementCategory`, `lookup_element`, `lookup_by_z`) with IUPAC atomic weights and default valences.
  - `app/src/chemistry.rs` — Valence and implicit hydrogen rules, aromaticity conversion, molecular properties (formula, exact mass, ion *m/z*, elemental %, estimated physicochemical properties), 2D clean, 3D optimization/rotation, tautomers, renumbering, flips, and transforms.
  - `app/src/graph.rs` — Molecular graph with adjacency, smallest set of smallest rings, and the aromaticity model for SMILES and CIP.
  - `app/src/stereo.rs` — Reading and drawing stereochemistry, CIP descriptors, and Clean. Use `snapshot`/`restore` around edits that change the neighbours of a centre.
  - `app/src/canon.rs` — Canonical atom order and SMILES writer.
  - `app/src/layout.rs` — 2D coordinates for a graph.
  - `app/src/validate.rs` — Structure check, shown by `app/src/ui/validation.rs`.
  - `app/src/aromaticity.rs` — Kekulé assignment by maximum matching and the aromatic/Kekulé toggle.
  - `app/src/isotopes.rs` — Isotopic masses and abundances from NIST, and isotope patterns.
  - `app/src/data_loss.rs` — What each interchange format cannot store. Update it when a format or the model changes.
  - `app/src/storage.rs` — Atomic file writes. Use `write_atomic` instead of `std::fs::write` for user files.
  - `app/src/recovery.rs` — Copies of unsaved work, offered after an unexpected exit.
  - `app/src/selection.rs` — Hit testing, copying, moving, aligning and deleting any page content. Update it when a new kind of object is added to `Page`.
  - `app/src/scene.rs` — `Surface` trait (implemented by egui's `Painter` and by the recorder for vector formats), text layout and bond clipping.
  - `app/src/export/` — SVG, PDF and PNG writers, and font metrics. They never draw page content themselves; that belongs in `render_page_content`.
  - `app/src/ui/` — Dialogs that do not depend on the application state.
  - `app/src/structure_tests.rs` — Rings, layout, CIP and SMILES against `reference_structures.tsv`. `check_external` writes results for a list of SMILES, to compare with other programs.
  - `app/src/chemistry_tests.rs` & `app/tests/data/` — Chemistry and format regression tests with PubChem reference values.
  - `app/src/templates.rs` — Built-in chemical template library (`Cycles`, `Chains`, `C-Groups`, `Miscellaneous`, `Amino Acids`, `Protecting Groups`) plus free placement, atom attachment, and bond fusion.
  - `app/src/formats.rs` — Parsers and writers for `.chemol.json` (and `.molsketch.json`), SMILES, MOL V2000, SDF and XYZ (with automatic bond perception).
  - `app/src/render.rs` — `ViewTransform`, `render_canvas`, `render_page_content` (shared by canvas, previews and exports), style preview rendering, and custom vector `ToolIcon` painting.
  - `app/src/theme.rs` — `UiThemeConfig`, `ThemePalette`, `CanvasColors`, Light/Dark palette presets, and `egui` style application.
  - `app/src/app.rs` and `app/src/app/` — `MolSketchApp` state, and its methods by area: `commands` (undo, clipboard, shortcuts), `file_ops`, `menu_bar`, `panels`, `canvas_input`, `modals`, `widgets`, `tests`.
  - `app/DESIGN.md` — Design principles, chemical rules, drawing defaults and known limits. Update it when a rule changes.
- `assets/` — `logo.png` is the original artwork, with a painted checkerboard. `logo-transparent.png` and `icon.png` are made from it and embedded by `app/src/ui/about.rs`.
- Root-level Craft Anything artifacts (`craft.json`, `feed.json`, `build-activity.log`, `agent-session.jsonl`, `investigation.cany/`, `checks/`, `capture/`, `pinned/`, `inbox/`) — Generated by the Craft Anything workflow. Do not edit these manually when modifying the application.

## Build, Run & Test Commands

Run all Cargo commands from `app/`:

```bash
cd app

# Type-check without building binaries
cargo check

# Lint strictly (must pass with zero warnings)
cargo clippy --all-targets -- -D warnings

# Run unit and headless egui UI tests
cargo test

# Run the desktop app in release mode
cargo run --release

# Build release binary (outputs to app/target/release/chemol)
cargo build --release
```

### Headless / Visual Inspection CLI Flags

`chemol` supports CLI flags useful for automated UI checks:

- `--screenshot <path>` (or `--screenshot=<path>`) — Launches, renders, and captures a screenshot to `<path>`. It does not write preferences or recovery copies.
- `--theme <name>` (or `--theme=<name>`) — Overrides the initial UI theme.
- `<file>` — Opens a file on startup.
- `--open-theme-picker` — Opens the theme picker modal on startup.
- `--open-about` — Opens the About window on startup.
- `--open-style-settings` — Opens the Document Style Settings modal on startup.

## Development Conventions & Guardrails

1. **Keep `app/src/app.rs` modular**: it holds only the application state and start-up. Put methods in the matching file of `app/src/app/`, and self-contained dialogs in `app/src/ui/`. `modals.rs` is still about 2,150 lines; split out the dialogs you touch.
2. **Avoid `f32: From<f64>` fallback warnings**: Always suffix float literals explicitly (e.g., `1.0_f32`) when calling `egui` constructors such as `Stroke::new(...)` to prevent future Rust compiler errors (issue #154024).
3. **Preserve startup & safety defaults**:
   - `DisplayPreferences::default().load_demo_on_startup` must remain `false` (canvas starts blank; demo molecules are loaded on demand).
   - `DisplayPreferences::default().confirm_on_close` must remain `true`.
4. **Verify UI stability tests**: `app::tests::document_style_settings_size_is_stable` tests headless `egui` layout across viewports (`1240x780`, `900x600`) and DPI scales (`1.0`, `1.25`, `1.5`, `2.0`). Always run `cargo test` after modifying modals or style previews.
5. **Scientific accuracy transparency**: Do not take code, data tables or constants from proprietary software; use published sources. Physicochemical estimations (`Molar Refractivity`, `Molar Volume`, `Parachor`, `Index of Refraction`, `Surface Tension`, `Density`, `Polarizability`, `Boiling Point`) use standard additive approximations and must remain marked as estimated.
6. **Own chemistry engine, minimal dependencies**: Implement chemistry in this crate. Do not add a dependency (including RDKit or other toolkits) without the maintainer's approval.
7. **Version control**: This repository uses Git with a root `.gitignore` excluding `app/target/` and Craft Anything workflow artifacts (`agent-session.jsonl`, `build-activity.log`, `inbox/`, `checks/`, `capture/`, `pinned/`, `investigation.cany/`, etc.). Keep commits scoped and run `cargo clippy --all-targets -- -D warnings` and `cargo test` before committing.

## Engineering Workflow (Implementation Tasks)

For feature, fix, or refactor tasks (skip Issue creation for pure Q&A):
1. **Plan first:** Check `git status --short`, `gh issue list`, and milestones. If none exist, propose a brief Milestone/Issue structure and agree on a concrete `#<n>` before editing code. If the user asks what to work on next, start from open Issues/Milestones.
2. **Scoped edits:** Read only relevant files/functions, preserve public contracts, avoid duplicating logic, and handle edge cases safely.
3. **Verify:** Run `cargo clippy --all-targets -- -D warnings` and `cargo test` after changes; never mark work done if checks fail.
4. **Traceability:** Make small atomic commits referencing the Issue (e.g. `feat: ... (#2)`), summarize modified files and test results, and close/update the Issue on GitHub.
