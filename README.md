<p align="center"><img src="assets/icon.png" width="128" alt="CheMol logo"></p>

# CheMol

**CheMol** is a native desktop chemical structure and reaction-scheme editor built in **Rust** with **egui / eframe (`0.31`)**.

It combines fast 2D skeletal drawing, reaction scheme tools, live molecular property calculations, journal-ready typographic style presets, and scientific file format I/O in a lightweight, self-contained native binary.

---

## Features

- **2D Structure & Reaction Editing**
  - Single, double, triple, aromatic, wedge (up/down), and wavy bonds with 30° angular snapping and optional grid snapping.
  - Periodic table selector, quick-access element palette, formal charges, isotopes, valences, radicals, atom numbering, and custom text labels.
  - Built-in template library: *Cycles*, *Chains*, *C-Groups*, *Miscellaneous*, *Amino Acids*, and *Protecting Groups* (free placement, atom attachment, and bond fusion).
  - Reaction arrows (forward, equilibrium, retrosynthetic, etc. with above/below conditions), `+` symbols, polymer brackets, and a dedicated **Draw** mode for vector shapes and annotations.
  - Multi-page documents with full Undo/Redo history.
  - Cut, copy, paste and duplicate; paste SMILES or Molfiles from other programs; copy as image.
  - Align and distribute molecules and objects.
  - Recovery of unsaved work after an unexpected exit.
- **Chemistry Engine**
  - Live **Calculated Properties** panel: molecular formula, exact mass, molecular weight, *m/z* ions (`M+`, `[M+H]+`, `M-`, `[M-H]-`), elemental composition %, ring count, and estimated physicochemical properties (Molar Refractivity, Molar Volume, Parachor, Index of Refraction, Surface Tension, Density, Polarizability, Boiling Point).
  - Valence validation and implicit hydrogen calculation (`Off`, `Hetero`, `Hetero & Terminal`, `All`).
  - **2D Clean**, **3D Coordinate Optimization** & interactive 3D rotation, aromaticity/Kekulé toggling, tautomer toggling, explicit H add/remove, flips and rotations that keep the configuration, and R/S and E/Z descriptors (CIP rules 1 and 2).
  - **Structure check** for valence, charge, stereochemistry and overlaps, with direct access to each problem.
  - Isotope pattern and common adducts for mass spectrometry.
  - **Offline IUPAC Nomenclature** (`Calculate > Generate IUPAC Name...`): generates systematic/retained IUPAC names locally via `chematic-chem` / `chematic-iupac` (`1.3.16`, `MIT OR Apache-2.0`) for alkanes, alkenes, alkynes, cycloalkanes, alcohols, aldehydes, ketones, carboxylic acids, esters, ethers, amines, amides, haloalkanes, simple aromatics/heterocycles, and explicit `R`/`S` and `E`/`Z` stereochemistry. Polycyclic/fused heterocycles, radicals, isotopes, R-groups, polymers, reactions, and disconnected mixtures without an unambiguous selection are reported as unsupported rather than guessed; generated names are not guaranteed to be Preferred IUPAC Names (PIN). Run `cargo test nomenclature` in `app/` to execute the nomenclature test suite.
- **Publication Styles & Modern UI Themes**
  - Pre-defined journal presets (*Default*, *ACS*, *Angewandte Chemie*, *Elsevier*, *Nature*, *Royal Society of Chemistry*, *Synlett*, *Synthesis*, *Tetrahedron*, etc.) with live WYSIWYG previews and custom user styles.
  - Multi-palette Light/Dark UI themes (including *Nord*, *Catppuccin*, and classic light chrome).
- **Scientific Format I/O**
  - **Project**: `.chemol.json` (plus backward-compatible `.molsketch.json` import).
  - **Chemistry**: canonical SMILES with stereochemistry (`.smi`), MDL MOL V2000 (`.mol`), multi-page SDF (`.sdf`), XYZ (`.xyz`, with automatic bond perception).
  - **Graphics**: Vector `.svg` and `.pdf`, and `.png` from 150 to 1200 dpi with optional transparent background. All of them match the canvas.

---

## Getting Started

### Prerequisites

- **Rust toolchain** (1.89 or newer) installed via [rustup.rs](https://rustup.rs/).
- On Linux, standard X11/Wayland development libraries required by `eframe`/`winit` (e.g., `libxcb`, `libxkbcommon`, `libwayland`, `libgl` / Mesa).

### Launch the Application

All Cargo commands are run from the `app/` directory:

```bash
cd app

# Run in release mode (recommended for smooth desktop performance)
cargo run --release
```

On Linux and macOS you can also use the launcher from the repository root, which builds when needed: `./run.sh`.

### Build a Standalone Binary

```bash
cd app
cargo build --release
```

The compiled executable will be at:

- Linux/macOS: `app/target/release/chemol`
- Windows: `app/target/release/chemol.exe`

### CLI Options

`chemol` also accepts launch flags useful for theming or automated visual inspection:

```bash
# Open a file
cargo run --release -- molecule.mol

# Override the initial UI theme
cargo run --release -- --theme "Nord"

# Open directly into the Theme Picker or Document Style Settings modal
cargo run --release -- --open-theme-picker
cargo run --release -- --open-style-settings

# Render a frame and save a screenshot to disk
cargo run --release -- --screenshot ./screenshot.png
```

---

## Development, Linting & Tests

Run these checks from `app/` before committing changes:

```bash
cd app

# Fast type-check
cargo check

# Strict linting (must pass with zero warnings)
cargo clippy --all-targets -- -D warnings

# Run unit tests and headless egui layout stability tests
cargo test
```

See [AGENTS.md](AGENTS.md) for detailed architecture notes and development conventions.

---

## Repository Structure

```text
.
├── AGENTS.md              # Architecture guide and coding conventions
├── assets/                # Logo (original and transparent) and program icon
├── LICENSE                # Apache License 2.0
├── README.md              # Project overview and usage guide
├── ROADMAP.md             # Known issues and planned work (Spanish)
├── run.sh                 # Build-and-launch script
└── app/                   # Rust crate (`chemol`)
    ├── Cargo.toml         # Crate manifest and dependencies
    ├── Cargo.lock         # Locked dependency versions
    ├── DESIGN.md          # Design principles, chemical rules & drawing defaults
    └── src/
        ├── main.rs        # Entry point, CLI flag parsing, eframe viewport setup
        ├── app.rs         # Main application state
        ├── app/           # Commands, menus, panels, dialogs, canvas input & tests
        ├── model.rs       # Document, Page, Atom, Bond, Style & Preferences types
        ├── chemistry.rs   # Valence, properties, 2D clean, 3D opt, tautomers, stereo
        ├── graph.rs       # Molecular graph, rings, aromaticity model
        ├── stereo.rs      # Wedges, E/Z and CIP descriptors
        ├── canon.rs       # Canonical order and SMILES
        ├── layout.rs      # 2D coordinates
        ├── validate.rs    # Structure check
        ├── aromaticity.rs # Kekulé assignment for aromatic systems
        ├── isotopes.rs    # Isotopic masses (NIST)
        ├── data_loss.rs   # What each file format cannot store
        ├── storage.rs     # Atomic file writes
        ├── recovery.rs    # Copies of unsaved work
        ├── selection.rs   # Copy, move, align and delete any content
        ├── ui/            # Dialogs independent of the application state
        ├── elements.rs    # Periodic table, IUPAC atomic weights & CPK colors
        ├── templates.rs   # Built-in chemical templates and attachment/fusion logic
        ├── formats.rs     # JSON, SMILES, MOL V2000, SDF & XYZ I/O
        ├── scene.rs       # Drawing surface shared by the canvas and the exports
        ├── export/        # SVG, PDF & PNG
        ├── render.rs      # 2D canvas renderer, style previews & vector tool icons
        └── theme.rs       # Light/Dark color palettes and egui style integration
```

---

## Scientific Accuracy Note

Atomic weights follow IUPAC standards, and valence/mass-spectrometry constants are documented in [app/DESIGN.md](app/DESIGN.md). Estimated physicochemical properties (*Molar Refractivity*, *Molar Volume*, *Parachor*, *Index of Refraction*, *Surface Tension*, *Density*, *Polarizability*, *Boiling Point*) use standard additive atomic/bond approximations and are marked as **estimated** in the UI.

---

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for the full text.
