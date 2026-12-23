# sheet-art

Generator for `crates/borealis-sheet/src/art.rs`: vector path tables for the Borealis character sheet
(frame, corners, header rule, divider, six ability sigils, hit-die and death-save glyphs, borealis ribbon),
in two sets: **Colour** (print palette) and **Ink** (black and greys only, richer filigree, rune ticks,
constellations and hatching, for the monochrome export mode).

The geometry core in `geom.mjs` is derived from anidoodle (Apache-2.0, (c) 2026 Alex Greenshpun; modified, see the header and `LICENSE-anidoodle`). No npm install needed.

```sh
# from app/
node tools/sheet-art/build.mjs                      # rewrites crates/borealis-sheet/src/art.rs (runs rustfmt)
node tools/sheet-art/build.mjs --svg /tmp/art-svg   # also writes one SVG per set and piece
node tools/sheet-art/preview.mjs <out-dir>          # PNG contact sheets (needs playwright-core from app/e2e)
```

Output is deterministic (seeded). After changing the art, update `GOLDEN_COUNTS` is automatic (generated); review the previews.

## Sheet designs (#87, spec §9)

The same run also builds the sheet designs (`design-build.mjs`): the general Borealis design (today's pieces re-slotted,
plus its edge details, aurora-curtain background and paper-fibre texture in `designs/general.mjs`), the 12 class designs
and the 12 SRD subclass expansions. The class and expansion modules in `designs/` are the approved art from
`specs/sheet-layout-editor/art/tools/`, copied unchanged except for import paths (style rules, palette and measurements:
`specs/sheet-layout-editor/art/README.md`). One more class design is drawn here, to the same rules: **Gunslinger**
(`designs/gunslinger.mjs`, the wild frontier: rope border, tooled-leather corners, a wanted-poster rule, a revolver
cylinder on a badge star, desert mesas at sunset; accent `#7B2D26`, wash `#A67C52`, background 0.22 / 0.16). It matches a
class named Gunslinger (a common homebrew class) and has no subclass expansions, since homebrew subclasses vary. It writes:

- `crates/borealis-sheet/designs/*.design.json`: the §9.3 manifests (matching by name only, S15);
- `crates/borealis-sheet/src/design/art.bin`: every piece with symbolic tones (ink, accent, wash, paper, mid, light),
  raw-deflated, coordinates as zigzag varint deltas in hundredths of a unit, whole circles as centre and radius
  (format in `src/design/pieces.rs`). About 0.8 MB.

It fails on a placement or stroke-floor violation (backgrounds are clipped at 30 pt, so only their strokes are checked).
After changing design art, run the crate's tests with `BOREALIS_UPDATE_GOLDEN=1` to refresh the per-layer coverage table
(`src/design/coverage.json`, needs `pdftoppm`) and the art snapshot (`tests/golden/design_art.txt`), and review both.
`SHEET_ART_SIZES=1` prints the largest pieces.

Files: `colour.mjs`, `ink.mjs` (the two designs), `glyphs.mjs` (small glyphs, `ornate` flag), `kit.mjs` (primitives),
`art.rs.tmpl` (Rust API and tests), `build.mjs` (emit), `preview.mjs`.
Print rules: strokes >= 0.3 pt at each piece's `nominal_scale` (sigils 0.4 pt/unit = 40 pt wide, glyphs 0.75).
