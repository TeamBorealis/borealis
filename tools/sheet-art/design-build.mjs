// Sheet designs (spec §9): writes the design manifests (crates/borealis-sheet/designs/*.design.json) and the art of
// every design as one compact binary resource (crates/borealis-sheet/src/design/art.bin), read by src/design/pieces.rs.
// Called by build.mjs. Deterministic (seeded). Fails on a placement or stroke-floor violation (the same checks as the
// approved art build in specs/sheet-layout-editor/art/tools/build.mjs, whose class and expansion modules live, unchanged
// but for import paths, in designs/).
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateRawSync } from "node:zlib";
import * as colour from "./colour.mjs";
import * as ink from "./ink.mjs";
import { bbox, circleOps, roundOps } from "./kit.mjs";
import { EDGE_MIN, PAPERS, SLOT_SIZES } from "./designs/common.mjs";
import * as general from "./designs/general.mjs";
import { expansions as expansionsA } from "./designs/expansions-a.mjs";
import { expansions as expansionsB } from "./designs/expansions-b.mjs";

export const CLASS_KEYS = ["barbarian", "bard", "cleric", "druid", "fighter", "monk", "paladin", "ranger", "rogue", "sorcerer", "warlock", "wizard", "gunslinger"];
const SLOTS = ["frame", "corner", "band", "sigil", "mark", "ornament", "edges", "background", "texture"];
const TONES = { ink: 0, accent: 1, gold: 1, wash: 2, paper: 3, mid: 4, light: 5 };
const MIN_STROKE_PT = 0.3;
const ABILITIES = ["str", "dex", "con", "int", "wis", "cha"];
/** today's heading star (layout::grid::Canvas::four_star, radius 2.4 pt) as a mark piece at 0.65 pt/unit */
const MARK_R = 2.4 / 0.65;

const problems = [];
const r2 = (n) => Math.round(n * 100) / 100;

function check(label, items, [w, h], scale, page = null, clipped = false) {
  for (const it of items) {
    if (!(it.fill in TONES) && !(it.stroke in TONES)) problems.push(`${label}: unknown tone ${it.fill ?? it.stroke}`);
    if (it.stroke && it.w * scale < MIN_STROKE_PT - 1e-6) problems.push(`${label}: stroke ${r2(it.w * scale)} pt < ${MIN_STROKE_PT} pt`);
    if (clipped) continue; // backgrounds are clipped to the 30 pt inset when drawn (§9.4)
    const b = bbox(roundOps(it.ops)), m = it.w ? it.w / 2 : 0;
    if (b.x0 - m < -0.5 || b.y0 - m < -0.5 || b.x1 + m > w + 0.5 || b.y1 + m > h + 0.5) problems.push(`${label}: item outside its ${w} x ${h} box ${JSON.stringify(b)}`);
    if (page) {
      const [W, H] = page;
      if (b.x0 - m < EDGE_MIN - 0.01 || b.y0 - m < EDGE_MIN - 0.01 || b.x1 + m > W - EDGE_MIN + 0.01 || b.y1 + m > H - EDGE_MIN + 0.01) problems.push(`${label}: art within ${EDGE_MIN} pt of the page edge ${JSON.stringify(b)}`);
    }
  }
}

/** rank edge details by distance from the nearest corner (they appear corners first, §9.9) */
const ranked = (slots, W, H) => slots.map((s) => ({ ...s, d: Math.min(...[[0, 0], [W, 0], [0, H], [W, H]].map(([x, y]) => Math.hypot(s.x - x, s.y - y))) }))
  .sort((a, b) => a.d - b.d || a.y - b.y || a.x - b.x).map((s, rank) => ({ ...s, rank }));

// ---- binary writer
class Bytes {
  constructor() { this.parts = []; }
  u8(v) { this.parts.push(Buffer.from([v])); }
  u16(v) { const b = Buffer.alloc(2); b.writeUInt16LE(v); this.parts.push(b); }
  u32(v) { const b = Buffer.alloc(4); b.writeUInt32LE(v); this.parts.push(b); }
  f32(v) { const b = Buffer.alloc(4); b.writeFloatLE(v); this.parts.push(b); }
  str(s) { const b = Buffer.from(s, "utf8"); this.u8(b.length); this.parts.push(b); }
  varint(v) { const out = []; let n = v; do { let byte = n & 0x7f; n = Math.floor(n / 128); if (n) byte |= 0x80; out.push(byte); } while (n); this.parts.push(Buffer.from(out)); }
  zz(v) { this.varint(v >= 0 ? v * 2 : -v * 2 - 1); }
  buffer() { return Buffer.concat(this.parts); }
}
const OP_TAG = { M: 0, L: 1, C: 2, Z: 3 };
/** a whole circle (kit.mjs circleOps: a move, four cubics, a close) is stored as centre and radius */
const CIRCLE_TAG = 4;
const circleAt = (ops, i) => {
  const m = ops[i], z = ops[i + 5];
  if (!m || m[0] !== "M" || !z || z[0] !== "Z" || !ops.slice(i + 1, i + 5).every((o) => o[0] === "C")) return null;
  const cy = m[2], r = ops[i + 1][6] - cy, cx = m[1] - r;
  if (!(r > 0)) return null;
  const want = circleOps(cx, cy, r);
  for (let j = 0; j < 6; j++) for (let n = 1; n < want[j].length; n++) if (Math.abs(want[j][n] - ops[i + j][n]) > 1e-6) return null;
  return [cx, cy, r];
};

/** a piece: name, size in units, nominal scale (pt per unit), items with an optional edge rank (group) */
function writePiece(out, p) {
  out.str(p.name); out.f32(p.w); out.f32(p.h); out.f32(p.scale); out.u32(p.items.length);
  const k = p.coarse ? 10 : 100; // page-sized pieces at 0.1 pt (as approved), fixed pieces at 0.01 units
  for (const it of p.items) {
    const tone = TONES[it.fill ?? it.stroke];
    out.u8((it.fill ? 1 : 2) | (tone << 4));
    if (it.stroke) out.f32(it.w);
    out.f32(it.alpha ?? 1); out.u16(it.group ?? 0);
    const body = new Bytes();
    let px = 0, py = 0, count = 0;
    const q = (v) => Math.round(Math.round(v * k) * (100 / k));
    const point = (x, y) => { body.zz(q(x) - px); body.zz(q(y) - py); px = q(x); py = q(y); };
    for (let i = 0; i < it.ops.length; i++, count++) {
      const c = circleAt(it.ops, i);
      if (c) { body.u8(CIRCLE_TAG); point(c[0], c[1]); body.varint(Math.round(c[2] * 100)); i += 5; continue; }
      const o = it.ops[i];
      body.u8(OP_TAG[o[0]]);
      for (let j = 1; j < o.length; j += 2) point(o[j], o[j + 1]);
    }
    out.u32(count); out.parts.push(body.buffer());
  }
}

const clampOps = (ops, w, h) => ops.map((o) => [o[0], ...o.slice(1).map((v, i) => Math.min(i % 2 ? h : w, Math.max(0, v)))]);
const fixed = (name, slot, items, extra = {}) => { const [w, h, scale] = SLOT_SIZES[slot]; check(name, items, [w, h], scale); return { name, w, h, scale, items, ...extra }; };
const pagePiece = (name, items, [W, H], coarse = true, clipped = false) => { check(name, items, [W, H], 1, [W, H], clipped); return { name, w: W, h: H, scale: 1, items, coarse }; };
const edgePiece = (name, slots, [W, H]) => {
  const items = ranked(slots, W, H).flatMap((e) => e.items.map((it) => ({ ...it, group: e.rank })));
  return pagePiece(name, items, [W, H]);
};
const markItems = () => {
  const q = MARK_R * 0.28, c = 5;
  const pts = [[c, c - MARK_R], [c + q, c - q], [c + MARK_R, c], [c + q, c + q], [c, c + MARK_R], [c - q, c + q], [c - MARK_R, c], [c - q, c - q]];
  return [{ ops: [["M", ...pts[0]], ...pts.slice(1).map((p) => ["L", ...p]), ["Z"]], fill: "gold", alpha: 1 }];
};

function generalPieces() {
  const out = [];
  for (const [set, mod, sfx] of [["colour", colour, ""], ["ink", ink, ".ink"]]) {
    out.push(fixed(`general.corner${sfx}`, "corner", mod.corner()));
    out.push({ name: `general.band${sfx}`, w: 612, h: 220, scale: 1, items: mod.ribbon().map((it) => ({ ...it, ops: clampOps(it.ops, 612, 220) })) });
    out.push({ name: `general.ornament${sfx}`, w: 400, h: 20, scale: 0.6, items: mod.divider() });
    out.push(fixed(`general.mark${sfx}`, "mark", markItems()));
    for (const k of ABILITIES) out.push({ name: `ability.${k}${sfx}`, w: 100, h: 100, scale: 0.4, items: mod.sigils[k]() });
    for (const [paper, [W, H]] of Object.entries(PAPERS)) {
      out.push(pagePiece(`general.frame${sfx}.${paper}`, mod.frame(W, H, paper === "a4" ? 131 : 121), [W, H], false));
      out.push(edgePiece(`general.edges${sfx}.${paper}`, general.edges(set === "ink")(W, H), [W, H]));
      out.push(pagePiece(`general.background${sfx}.${paper}`, general.background(set === "ink")(W, H), [W, H], true, true));
    }
  }
  const tex = general.texture()();
  check("general.texture", tex.items, [tex.w, tex.h], 1);
  out.push({ name: "general.texture", w: tex.w, h: tex.h, scale: 1, items: tex.items });
  return out;
}

function classPieces(mod) {
  const D = mod.design, out = [];
  for (const isInk of [false, true]) {
    const art = mod.draw(isInk), sfx = isInk ? ".ink" : "";
    for (const slot of ["corner", "band", "sigil", "mark", "ornament"]) out.push(fixed(`${D.key}.${slot}${sfx}`, slot, art[slot]()));
    for (const [paper, [W, H]] of Object.entries(PAPERS)) {
      out.push(pagePiece(`${D.key}.frame${sfx}.${paper}`, art.frame(W, H), [W, H]));
      out.push(edgePiece(`${D.key}.edges${sfx}.${paper}`, art.edges(W, H), [W, H]));
      out.push(pagePiece(`${D.key}.background${sfx}.${paper}`, art.background(W, H), [W, H], true, true));
    }
    if (!isInk) {
      const tex = art.texture();
      check(`${D.key}.texture`, tex.items, [tex.w, tex.h], 1);
      out.push({ name: `${D.key}.texture`, w: tex.w, h: tex.h, scale: 1, items: tex.items });
    }
  }
  return out;
}

const expansionPieces = (E) => [false, true].flatMap((isInk) => ["sigil", "ornament"].map((slot) => fixed(`${E.key}.${slot}${isInk ? ".ink" : ""}`, slot, E[slot](isInk))));

/** the §9.3 manifests, exactly as the approved art build writes them (matching by name only, S15) */
const classManifest = (D) => ({
  format: "borealis.sheet-design", version: 1, id: `class.${D.key}`, kind: "class", name: D.name, extends: "general",
  match: { classNames: D.match.classNames }, colors: { accent: D.accent, wash: D.wash },
  art: Object.fromEntries(SLOTS.map((s) => [s, `${D.key}.${s}`])),
  background: { maxOpacity: D.maxOpacity, inkMaxOpacity: D.inkMaxOpacity },
  ink: Object.fromEntries(SLOTS.filter((s) => s !== "texture").map((s) => [s, `${D.key}.${s}.ink`])),
});
const expansionManifest = (E) => ({
  format: "borealis.sheet-design", version: 1, id: `expansion.${E.cls}.${E.key}`, kind: "expansion", name: E.name, extends: `class.${E.cls}`,
  match: { subclassNames: E.subclassNames },
  override: { accent: E.accent, sigil: `${E.key}.sigil`, ornament: `${E.key}.ornament` },
  ink: { sigil: `${E.key}.sigil.ink`, ornament: `${E.key}.ornament.ink` },
});
/** the general design: today's art re-slotted (it has no class sigil: "none") */
const generalManifest = () => {
  const D = general.design;
  return {
    format: "borealis.sheet-design", version: 1, id: "general", kind: "general", name: D.name,
    colors: { accent: D.accent, wash: D.wash },
    art: { ...Object.fromEntries(SLOTS.map((s) => [s, `general.${s}`])), sigil: "none" },
    background: { maxOpacity: D.maxOpacity, inkMaxOpacity: D.inkMaxOpacity },
    ink: { ...Object.fromEntries(SLOTS.filter((s) => s !== "texture").map((s) => [s, `general.${s}.ink`])), sigil: "none" },
  };
};

export async function buildDesigns(appRoot) {
  const classes = [];
  for (const key of CLASS_KEYS) classes.push(await import(`./designs/${key}.mjs`));
  const pieces = [...generalPieces(), ...classes.flatMap(classPieces), ...[...expansionsA, ...expansionsB].flatMap(expansionPieces)];
  const names = new Set();
  for (const p of pieces) { if (names.has(p.name)) problems.push(`duplicate piece ${p.name}`); names.add(p.name); }
  if (problems.length) { process.stderr.write(problems.map((p) => "FAIL " + p).join("\n") + "\n"); process.exit(1); }

  const out = new Bytes();
  out.parts.push(Buffer.from("BSDA")); out.u8(1); out.u32(pieces.length);
  const sizes = [];
  for (const p of pieces) { const n = out.parts.length; writePiece(out, p); sizes.push([p.name, out.parts.slice(n).reduce((a, b) => a + b.length, 0)]); }
  if (process.env.SHEET_ART_SIZES) for (const [n, b] of sizes.sort((a, b) => b[1] - a[1]).slice(0, 25)) process.stdout.write(`${b}\t${n}\n`);
  const raw = out.buffer();
  writeFileSync(join(appRoot, "crates/borealis-sheet/src/design/art.bin"), deflateRawSync(raw, { level: 9 }));

  const dir = join(appRoot, "crates/borealis-sheet/designs");
  rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
  const json = (o) => JSON.stringify(o, null, 2) + "\n";
  writeFileSync(join(dir, "general.design.json"), json(generalManifest()));
  for (const mod of classes) writeFileSync(join(dir, `class.${mod.design.key}.design.json`), json(classManifest(mod.design)));
  for (const E of [...expansionsA, ...expansionsB]) writeFileSync(join(dir, `expansion.${E.cls}.${E.key}.design.json`), json(expansionManifest(E)));
  return { pieces: pieces.length, raw: raw.length };
}
