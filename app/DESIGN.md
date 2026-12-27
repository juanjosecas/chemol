# CheMol Design Reference

What CheMol calculates and draws, the rules behind it, and why each default exists. CheMol is a research tool: a result must be traceable to a published convention, or be labelled as an estimate.

When a rule here and the code disagree, one of them is a bug. Update both in the same commit. Planned work is in [ROADMAP.md](../ROADMAP.md).

## 1. Principles

1. **Correct before convenient.** A missing answer is better than a wrong formula, mass or stereodescriptor.
2. **No silent loss.** A format that cannot store something must say so.
3. **What you see is what you publish.** The canvas and every export must show the same drawing.
4. **Own engine, few dependencies.** Chemistry code is written in Rust in this repository. A new dependency needs a reason that a modest amount of local code cannot meet.

Principles 1 to 3 are goals that the current version does not fully meet; the roadmap lists the known gaps.

## 2. Mass and composition

| Item | Rule | Basis |
|---|---|---|
| Atomic weights | Table in `elements.rs` | IUPAC standard atomic weights |
| Electron mass | `0.0005486 Da` | CODATA value, rounded |
| ¹H mass | `1.007825 Da` | Standard isotopic mass, rounded |
| Formula order | C, H, then alphabetical; all alphabetical without C | Hill system |
| Composition | `100 × element mass / formula weight` | Definition |
| Positive ions | `m/z = M/z − mₑ` | Loss of one electron per charge |
| Negative ions | `m/z = M/z + mₑ` | Gain of one electron per charge |
| `[M+H]⁺`, `[M−H]⁻` | Add or remove ¹H, then apply the electron correction | Definition |

Isotope labels replace the element's mass with the isotopic mass from NIST (`isotopes.rs`), in both the exact mass and the formula weight. A mass number missing from that table falls back to the integer.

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
| Ring detection | Shortest cycle through each bond, 3 to 8 members |
| Aromatic rings | Six atoms that all carry a ring double or aromatic bond; five atoms where the only one without it is N, O, S or Se |
| 2D clean | Iterative relaxation of bond lengths, ring shape, angles and overlaps; keeps the centroid |
| 3D optimization | Geometric relaxation. It is not a force field and gives no energies |
| Tautomers | Single keto–enol or amide–imidic switch |
| R/S descriptors | Experimental. Ranks direct neighbours by atomic number; when two tie, no descriptor is given. Full CIP is planned |
| XYZ import | Bonds inferred from interatomic distances and covalent radii |

### File formats

- MOL and SDF are V2000 only, up to 999 atoms and bonds, and are written in Kekulé form.
- SMILES does not carry stereochemistry yet, in either direction. The application warns about it.
- `data_loss.rs` lists what each format would drop. Saving with losses asks first and leaves the document marked as unsaved.
- Files are written to a temporary file and then renamed (`storage.rs`).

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

The canvas uses 3 px per pt at 100% zoom.

| Setting | Default | Reason |
|---|---|---|
| Bond length | 46 px (15.33 pt) | Readable on screen; journal presets replace it |
| Bond angle snap | 30° | Fits zigzag chains and hexagonal rings |
| Double-bond spacing | 6.5 px | About 14% of the bond length |
| Line width | 2 px (0.67 pt) | Clear at 100% zoom |
| Bold bond width | 2.2 pt; wedge end is 1.5 times wider | Wedges stay distinct from plain bonds |
| Atom labels | 10 pt Arial | Common in journal guidelines |
| Grid | 23 px | Half a bond length |
| Zoom | 10% to 1400% | From full page to single-bond detail |

Journal presets and author guidelines live in `model.rs`. Check them against the publisher's current instructions before submission.

## 7. Adding or changing a rule

1. State the convention or publication it follows, or label the result as estimated.
2. Add a test with a reference value obtained outside CheMol.
3. Record the rule and its limits here.
4. Do not take code, data tables or constants from proprietary software. Use published sources.
