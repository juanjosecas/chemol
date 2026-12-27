# CheMol Design Reference

What CheMol calculates and draws, the rules behind it, and why each default exists. CheMol is a research tool: a result must be traceable to a published convention, or be labelled as an estimate.

When a rule here and the code disagree, one of them is a bug. Update both in the same commit. Planned work is in [ROADMAP.md](../ROADMAP.md).

## 1. Principles

1. **Correct before convenient.** A missing answer is better than a wrong formula, mass or stereodescriptor.
2. **No silent loss.** A format that cannot store something must say so.
3. **What you see is what you publish.** The canvas and every export must show the same drawing.
4. **Own engine, few dependencies.** Chemistry code is written in Rust in this repository. A new dependency needs a reason that a modest amount of local code cannot meet.

Principles 1 and 2 are goals that the current version does not fully meet; the roadmap lists the known gaps.

## 2. Mass and composition

| Item | Rule | Basis |
|---|---|---|
| Atomic weights | Table in `elements.rs` | IUPAC standard atomic weights |
| Electron mass | `0.0005486 Da` | CODATA value, rounded |
| ¹H mass | `1.007825 Da` | Standard isotopic mass, rounded |
| Formula order | C, H, then alphabetical; all alphabetical without C | Hill system |
| Composition | `100 × element mass / formula weight` | Definition |
| Ions | `m/z = (M − z·mₑ) / abs(z)`, with `z` signed | One electron lost or gained per charge |
| `[M+H]⁺`, `[M+NH₄]⁺`, `[M+Na]⁺`, `[M+K]⁺`, `[M−H]⁻` | Add or remove the most abundant isotopes, then apply the electron correction | Definition |
| Isotope pattern | Convolution of the natural abundances of each element, grouped by mass number; peaks from 0.1% | NIST abundances (`isotopes.rs`) |

Isotope labels replace the element's mass with the isotopic mass from NIST (`isotopes.rs`), in both the exact mass and the formula weight. A mass number missing from that table falls back to the integer.

A structure with a net charge is taken as the ion itself: only its own *m/z* is given, without adducts. The isotope pattern has unit resolution, so peaks of the same mass number are merged at their mean mass. Elements without a natural isotopic composition have no pattern.

## 3. Valence and hydrogens

- Implicit hydrogens fill the lowest standard valence that fits the bond-order sum, formal charge and unpaired electrons.
- They are added only to B, C, N, O, F, Si, P, S, Cl, As, Se, Br and I.
- A positive charge adds one bonding position to N, P, O, S, Se and the halogens. A negative charge removes one, except on B, where it adds one (as in BH₄⁻).
- Any charge on C or Si removes one bonding position (CH₃⁺ and CH₃⁻).
- An explicit valence set by the user overrides the standard valences.
- Input limits: valence 0 to 8, charge −8 to +8, mass number 1 to 999.

- Aromatic bonds are resolved to a Kekulé form before counting. `aromaticity.rs` finds a maximum matching over the whole fused system and serves carbons first, so a leftover nitrogen becomes N–H, as in pyrrole.
- A hydrogen count declared by an imported file (`[nH]`, or the MOL valence field) overrides the rules until the atom or its bonds are edited.

## 4. Structure operations

| Operation | Method |
|---|---|
| Rings | Smallest set of smallest rings, of any size (Horton candidates reduced over GF(2), `graph.rs`) |
| Aromatic circles and the aromatic/Kekulé toggle | Six atoms that all carry a ring double or aromatic bond; five atoms where the only one without it is N, O, S or Se |
| 2D layout and clean | See "Layout" below. A selection of part of a molecule is only relaxed |
| 3D optimization | Geometric relaxation. It is not a force field and gives no energies |
| Tautomers | Single keto–enol or amide–imidic switch |
| R/S and E/Z | See "Stereochemistry" below |
| XYZ import | Bonds inferred from interatomic distances and covalent radii |

### Aromaticity

Two models are used on purpose:

- **Display** (circles, aromatic/Kekulé toggle): the strict rule in the table above.
- **SMILES, canonical order and CIP**: a ring, or a fusion of up to six rings, is aromatic when all its atoms can take part and their π electrons add up to 4n + 2. A ring double bond gives one electron per atom; N, O, S and Se with only single bonds give two; a carbon doubly bonded to an electronegative atom outside the ring gives none. The result does not depend on the Kekulé form that was drawn.

### Stereochemistry

- A wedge or hash bond describes the atom at its narrow end only. Tetrahedral centres are C, Si, Ge, B⁻, N⁺, P, As, S and Se, with a lone pair counted where there is one. Neutral nitrogen counts only when rings prevent it from inverting.
- A double bond is E or Z as drawn, except in rings of fewer than eight atoms. Crossed lines, or a wavy bond next to it, mean that it is not known.
- R/S and E/Z follow the hierarchical digraph of IUPAC 2013 (P-92) with rules 1a, 1b and 2. In aromatic systems, duplicate atoms take the mean atomic number over the possible partners. Double bonds to four-coordinate P and S count as single ones.
- **Limits:** rules 3 to 5 are missing. Centres that differ only in the configuration of their branches (including pseudoasymmetric r/s) get no descriptor. Allenes, atropisomers and coordination geometries are not supported.
- Flips turn the molecule over, swapping wedges and hashes, so they never produce the enantiomer. Adding or removing hydrogens also keeps the configuration.
- 3D rotation moves the atoms but not the wedges, so stereochemistry must not be read from a rotated view.

### SMILES

- Output is canonical for CheMol: the same molecule always gives the same string, whatever the drawing order or Kekulé form. It is not the canonical string of other programs.
- Tetrahedral (`@`, `@@`, `@TH`) and double-bond (`/`, `\`) marks are read and written. Marks that symmetry makes meaningless are dropped. Allene, square planar, bipyramidal and octahedral classes are skipped with a warning.
- Drawn hydrogen atoms are written as hydrogen counts.
- If the layout cannot show a stereo element, the double bond is drawn as undefined or the wedge is left out, and the application says how many were lost.

### Layout

Ring systems are built from regular polygons. Bridged systems and macrocycles are relaxed from several starting points and the least strained drawing is kept. Chains grow at 120° and honour E/Z. Overlaps are removed by flipping branches first, then by bending or changing bond lengths. Clean keeps the center and the approximate orientation, and redraws wedges, so a wedge that defines no configuration disappears.

### Structure check

*Calculate > Check Structure* lists valence errors, unusual charges, stereocentres and double bonds without configuration, wedges without effect, overlapping atoms and crossing bonds. Atoms next to a wavy bond and crossed double bonds count as deliberately undefined.

### File formats

- MOL and SDF are V2000 only, up to 999 atoms and bonds, and are written in Kekulé form.
- MOL bond stereo 3 is an undefined ("either") double bond.
- `data_loss.rs` lists what each format would drop. Saving with losses asks first and leaves the document marked as unsaved.
- Files are written to a temporary file and then renamed (`storage.rs`).
- Unsaved work is copied every 20 seconds to the `recovery` folder next to the preferences (`recovery.rs`) and offered after an unexpected exit. A normal exit deletes the copy.

## 5. Estimated properties

These are additive approximations from atom, bond and ring contributions in `chemistry.rs`. They have not been validated against experimental data and must stay marked as **estimated** in the interface.

| Property | Relation |
|---|---|
| Molar refractivity (MR), molar volume (V), parachor (P) | Sum of contributions |
| Index of refraction | Lorentz–Lorenz: `n = √((1 + 2r) / (1 − r))`, with `r = MR / V` |
| Surface tension | Macleod–Sugden: `γ = (P / V)⁴` |
| Density | `formula weight / V` |
| Polarizability | `0.39643 × MR` (10⁻²⁴ cm³) |
| Boiling point | Joback-style group sum |

## 6. Drawing defaults

The canvas uses 3 px per pt at 100% zoom, for lines and text alike.

| Setting | Default | Reason |
|---|---|---|
| Bond length | 46 px (15.33 pt) | Readable on screen; journal presets replace it |
| Bond angle snap | 30° | Fits zigzag chains and hexagonal rings |
| Double-bond spacing | 6.5 px | About 14% of the bond length |
| Line width | 2 px (0.67 pt) | Clear at 100% zoom |
| Bold bond width | 2.2 pt; wedge end is 1.5 times wider | Wedges stay distinct from plain bonds |
| Atom labels | 10 pt Arial | Common in journal guidelines |
| Arrow and bracket text | 85% of the label size | Subordinate to the structures |
| Atom numbers, map numbers, R/S and E/Z | 60% of the label size | Readable without competing with labels |
| Grid | 23 px | Half a bond length |
| Zoom | 10% to 1400% | From full page to single-bond detail |

Journal presets and author guidelines live in `model.rs`. Check them against the publisher's current instructions before submission.

### Labels

- The element symbol is centered on the atom; hydrogens, charge and isotope go around it.
- Bonds stop at the label. Nothing is painted behind it, so transparent backgrounds stay clean.
- Subscripts and superscripts are drawn as smaller shifted text, at 70% of the size.

### Figures

`render.rs` draws the page once, through the `Surface` trait of `scene.rs`. The canvas, the previews and the exports use that same code, so an object added there reaches every format.

| Output | Method | Limits |
|---|---|---|
| SVG | Recorded primitives, at physical size | Text needs the font on the reader's system |
| PDF | Own writer; one page for each page with content | Uses the standard Helvetica, Times, Courier and Symbol fonts without embedding them. Arial becomes Helvetica. Characters outside those fonts are an error |
| PNG and clipboard image | egui shapes filled by a small rasterizer; 150 to 1200 dpi, optional transparency | Letters use the interface font, as on the canvas, not the font of the document style. 120 million pixels at most |

Figures use the light sheet colors, omit editing marks, and are framed by the content plus the style margin.

## 7. Adding or changing a rule

1. State the convention or publication it follows, or label the result as estimated.
2. Add a test with a reference value obtained outside CheMol.
3. Record the rule and its limits here.
4. Do not take code, data tables or constants from proprietary software. Use published sources.
