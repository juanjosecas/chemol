<p align="center"><img src="assets/icon.png" width="128" alt="CheMol logo"></p>

# CheMol

[![Release](https://github.com/juanjosecas/chemol/actions/workflows/release.yml/badge.svg)](https://github.com/juanjosecas/chemol/actions/workflows/release.yml)
[![Release-plz](https://github.com/juanjosecas/chemol/actions/workflows/release-plz.yml/badge.svg)](https://github.com/juanjosecas/chemol/actions/workflows/release-plz.yml)
[![GitHub Release](https://img.shields.io/github/v/release/juanjosecas/chemol)](https://github.com/juanjosecas/chemol/releases)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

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

## Download and install

CheMol is written in **Rust** and uses a native desktop interface (egui/eframe). It does not need Python, Conda, Mamba, pip, uv, Node.js, or Docker. Choose one of these options:

| Goal | Recommended method | Rust needed on your computer? |
| --- | --- | --- |
| **Just use CheMol** | Download the appropriate archive from [Releases](https://github.com/juanjosecas/chemol/releases) when one is available | **No** |
| **Run the latest source code** | Clone the repository and use `./run.sh` (Linux/macOS) or `cargo run --release` | **Yes** |
| **Build your own executable** | `cargo build --release --locked` | **Yes** |
| **Generate Linux and Windows downloads** | GitHub Actions [Build and release](.github/workflows/release.yml) | **No, GitHub compiles them** |

### Option A — Download a precompiled executable (easiest)

Open the [CheMol Releases page](https://github.com/juanjosecas/chemol/releases). If a published release exists, download the file that matches your operating system:

- **Linux x86-64:** `chemol-linux-x86_64.tar.gz`. Extract it and run `chemol` (you may need `chmod +x chemol`).
- **Windows x86-64:** `chemol-windows-x86_64.zip`. Extract it and launch `chemol.exe`.

Release archives contain the compiled application and license, not a traditional system installer. On Linux, some system graphics libraries are still required. On Windows, an unsigned executable may trigger a security warning; only run files obtained from a source you trust. Releases appear after a successful tagged build; **a workflow file alone does not create a published release**.

### Option B — Download source code and run it

Install [Git](https://git-scm.com/downloads) and the [Rust toolchain](https://rustup.rs/) (**Rust 1.89 or newer**), then:

```bash
git clone https://github.com/juanjosecas/chemol.git
cd chemol
```

Alternatively, use **Code → Download ZIP** on GitHub, extract it and open a terminal in the extracted directory. Git is preferable if you expect to update the program.

**Fedora (Linux)** — prepare standard Rust/desktop build tools:

```bash
sudo dnf install git gcc gcc-c++ make pkgconf-pkg-config \
    libxkbcommon-devel wayland-devel libxcb-devel mesa-libGL-devel
```

**Ubuntu/Debian (Linux):**

```bash
sudo apt update
sudo apt install git build-essential pkg-config \
    libxkbcommon-dev libwayland-dev libxcb-render0-dev \
    libxcb-shape0-dev libxcb-xfixes0-dev libgl1-mesa-dev
```

Then install Rust through [rustup.rs](https://rustup.rs/) if it is not already installed. Verify:

```bash
rustc --version
cargo --version
```

**Launch on Linux/macOS**, from the repository root:

```bash
./run.sh
```

This script uses `cargo run --release`: it compiles the program if needed, then opens it.

**Windows:** install [Rust via rustup](https://rustup.rs/) (choose the default stable MSVC toolchain and install the Visual Studio C++ Build Tools if prompted) and Git. From PowerShell:

```powershell
git clone https://github.com/juanjosecas/chemol.git
cd chemol\app
cargo run --release --locked
```

CheMol currently has no Python package or Docker installation: the source is a Rust Cargo project. Conda/Mamba and uv are not needed.

### Option C — Build a standalone executable locally

From the repository root, run:

```bash
cd app
cargo build --release --locked
```

The output is:

| System | Executable |
| --- | --- |
| Linux | `app/target/release/chemol` |
| Windows | `app/target/release/chemol.exe` |
| macOS (source build) | `app/target/release/chemol` |

Paths above are relative to the **repository root** (not to `app/`). On Windows, building natively using the MSVC toolchain is the simplest path. On Linux, binaries can depend on system graphics libraries and the glibc version used during compilation; they are not universally portable to every distribution.

To run the compiled executable from the repository root (Linux):

```bash
./app/target/release/chemol
```

On Windows (PowerShell):

```powershell
.\app\target\release\chemol.exe
```

To update a Git clone and rebuild:

```bash
git pull --ff-only
cd app
cargo build --release --locked
```

### Optional development environments

You **do not need** `pip`, `uv`, Conda, Mamba, or Docker for CheMol. They are Python/container tools and installing them will not compile the Rust application. Cargo downloads and compiles Rust dependencies declared in `app/Cargo.toml`; `app/Cargo.lock` pins their resolved versions.

## Automated releases with GitHub Actions

The repository includes [`.github/workflows/release.yml`](.github/workflows/release.yml).

- **Manual build:** open [Actions → Build and release](https://github.com/juanjosecas/chemol/actions/workflows/release.yml) and select **Run workflow**. It builds and tests both platforms; the ZIP/TAR.GZ files are downloadable as workflow artifacts. It does **not** publish a Release from an untagged manual run.
- **Published release:** push a version tag such as `v0.1.0`. GitHub Actions tests and compiles on **Ubuntu (Linux x86-64)** and **Windows (x86-64)**, then creates a GitHub Release containing both binaries if both builds succeed.

Example commands for a maintainer (choose an unused version tag):

```bash
git tag v0.1.0
git push origin v0.1.0
```

Use the [Releases page](https://github.com/juanjosecas/chemol/releases) to download published binaries. Each job uses `cargo test --locked` followed by `cargo build --locked --release`. The existing [CI workflow](.github/workflows/ci.yml) still handles push/PR checks independently.

**Limitations:** this first distribution workflow creates portable archives rather than `.deb`, `.rpm`, `.msi` or `.exe` installers. Linux builds target the runner's glibc environment. The Windows executable is not code-signed, and no macOS binary is generated. A workflow definition is not proof of a successful cross-platform build; check the Actions results before considering a release verified.

### Opening files and command-line options

Examples from the repository root, using Cargo:

```bash
cd app

# Open a molecule
cargo run --release -- molecule.mol

# Start with a chosen interface theme
cargo run --release -- --theme "Nord"

# Open theme/style dialogs
cargo run --release -- --open-theme-picker
cargo run --release -- --open-style-settings

# Capture a screenshot
cargo run --release -- --screenshot ./screenshot.png
```

After building, the same options work with `./target/release/chemol` (Linux/macOS) or `.\target\release\chemol.exe` (Windows).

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

## Building Release Executables

Run `./build.sh` from the repository root to build release binaries into `dist/` (which is ignored by Git):

```bash
./build.sh
```

- **Linux:** Always built to `dist/chemol`.
- **Windows (`.exe`):** Cross-compiled to `dist/chemol.exe` automatically when the `x86_64-pc-windows-gnu` target and MinGW linker (`mingw-w64`) are installed:
  ```bash
  rustup target add x86_64-pc-windows-gnu
  ```
- **macOS:** Must be built natively on macOS (`cargo build --release` in `app/`).

---

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for the full text.
