// Shared geometry, tones and helpers for the class sheet designs (spec §9).
// Drawing primitives come from the app's sheet-art kit (anidoodle-derived, Apache-2.0), so every
// piece here uses the same item format as app/crates/borealis-sheet/src/art.rs:
//   { ops: [["M",x,y],["L",x,y],["C",...],["Z"]], fill?: tone, stroke?: tone, w?: width, alpha?: 0..1 }
// Tones are symbolic: ink, accent, wash, paper, mid, light (+ "gold" from the shared ability sigils = accent).
export * from "../kit.mjs";
export { arc, oval, rng, sample, displace } from "../geom.mjs";
import { circleOps, polar, spline } from "../kit.mjs";

export const TAU = Math.PI * 2;
export const PAPERS = { letter: [612, 792], a4: [595, 842] };
export const PAPER_RGB = { colour: "#FFFFFF", ink: "#FFFFFF" }; // S14: sheets are white, the page is never filled
export const INK_TEXT = "#1F272B";
/** paper-white veil behind every block = VEIL x the background strength (§9.9 says 0.65; S15 raises it to 0.8 so the
 * background can be stronger in margins while text areas stay at the same 1.15:1) */
export const VEIL = 0.8;

// Page geometry shared by every design (points). Nothing is drawn closer than EDGE_MIN to the page edge (§9.4).
export const EDGE_MIN = 12;
export const FRAME_OUT = 20; // outer frame line
export const FRAME_IN = 26; // inner frame line
export const FRAME_MID = 23; // centre of the edge-detail channel between the two lines
export const CLIP_IN = 30; // background and texture are clipped to this inset
export const CORNER = { units: 124, scale: 0.5, at: 12 }; // corner piece: 124 units at 0.5 pt/unit, origin 12 pt in
export const BAND = { w: 612, h: 62, y: 26 }; // header band: 612 x 62, top at y 26, scaled in width only
export const SLOT_SIZES = {
  corner: [124, 124, 0.5], sigil: [100, 100, 0.36], mark: [10, 10, 0.65], ornament: [60, 20, 0.6], band: [612, 62, 1],
};

/** Tone palettes: colour uses the design's accent and wash; ink is black and greys only (S5). */
export const tones = (design, ink) => ink
  ? { ink: "#000000", accent: "#000000", gold: "#000000", wash: "#4D4D4D", paper: "#FFFFFF", mid: "#595959", light: "#8C8C8C" }
  : { ink: INK_TEXT, accent: design.accent, gold: design.accent, wash: design.wash, paper: PAPER_RGB.colour, mid: "#4E585D", light: "#C8C8C8" };

// ---- extra primitives
export const ellipsePts = (cx, cy, rx, ry, rot = 0, n = 64, a0 = 0, a1 = TAU) =>
  Array.from({ length: n }, (_, i) => {
    const a = a0 + ((a1 - a0) * i) / (n - 1), x = Math.cos(a) * rx, y = Math.sin(a) * ry;
    return [cx + x * Math.cos(rot) - y * Math.sin(rot), cy + x * Math.sin(rot) + y * Math.cos(rot)];
  });
/** stroked closed ellipse (exact spline through 48 points) */
export const ellipseLine = (cx, cy, rx, ry, rot, w, tone = "ink", alpha = 1) =>
  ({ ops: spline(ellipsePts(cx, cy, rx, ry, rot, 48).slice(0, -1), true), stroke: tone, w, alpha });
/** stroked open arc (exact spline) */
export const arcLine = (cx, cy, r, a0, a1, w, tone = "ink", alpha = 1, n = 0) => {
  const k = n || Math.max(4, Math.ceil((Math.abs(a1 - a0) * r) / 8) + 1);
  return { ops: spline(Array.from({ length: k }, (_, i) => polar(cx, cy, r, a0 + ((a1 - a0) * i) / (k - 1))), false), stroke: tone, w, alpha };
};
/** dashed arc as short straight dashes (the PDF art format has no dash pattern) */
export const dashArc = (cx, cy, r, a0, a1, dash, gap, w, tone = "ink", alpha = 1) => {
  const pairs = [], step = (dash + gap) / r, d = dash / r;
  for (let a = a0; a + d <= a1 + 1e-6; a += step) pairs.push([polar(cx, cy, r, a), polar(cx, cy, r, a + d)]);
  return { ops: pairs.flatMap(([p, q]) => [["M", ...p], ["L", ...q]]), stroke: tone, w, alpha };
};
/** ring of radial ticks */
export const tickRing = (cx, cy, r0, r1, n, w, tone = "ink", alpha = 1, a0 = 0, every = 0, r1long = r1) => ({
  ops: Array.from({ length: n }, (_, i) => { const a = a0 + (i * TAU) / n, rr = every && i % every === 0 ? r1long : r1; return [["M", ...polar(cx, cy, r0, a)], ["L", ...polar(cx, cy, rr, a)]]; }).flat(),
  stroke: tone, w, alpha,
});
/** tapered wedge (ray) from radius r0 to r1 at angle a, half-widths h0 at r0 and h1 at r1 (radians) */
export const ray = (cx, cy, a, r0, r1, h0, h1 = 0) => [polar(cx, cy, r0, a - h0), polar(cx, cy, r1, a - h1), ...(h1 ? [polar(cx, cy, r1, a + h1)] : []), polar(cx, cy, r0, a + h0)];
/** rounded arch outline: rectangle x0..x1 from base y up to the spring line, then a semicircle */
export const archPts = (x0, x1, base, spring, n = 24) => {
  const cx = (x0 + x1) / 2, r = (x1 - x0) / 2;
  return [[x0, base], [x0, spring], ...Array.from({ length: n }, (_, i) => polar(cx, spring, r, Math.PI + (Math.PI * (i + 1)) / (n + 1))), [x1, spring], [x1, base]];
};
/** straight polyline stroke with exact corners, built from points */
export const polyLine = (pts, w, tone = "ink", alpha = 1, closed = false) => ({ ops: [["M", ...pts[0]], ...pts.slice(1).map((p) => ["L", ...p]), ...(closed ? [["Z"]] : [])], stroke: tone, w, alpha });
/** filled polygon with an explicit alpha */
export const fillPoly = (pts, tone, alpha = 1) => ({ ops: [["M", ...pts[0]], ...pts.slice(1).map((p) => ["L", ...p]), ["Z"]], fill: tone, alpha });
/** offset a convex-ish polygon towards its centroid by d (good enough for bevel lines) */
export const insetPoly = (pts, d) => {
  const n = pts.length;
  return pts.map((p, i) => {
    const a = pts[(i - 1 + n) % n], b = pts[(i + 1) % n];
    const n1 = norm([p[1] - a[1], a[0] - p[0]]), n2 = norm([b[1] - p[1], p[0] - b[0]]);
    const m = norm([n1[0] + n2[0], n1[1] + n2[1]]), k = d / Math.max(0.35, m[0] * n1[0] + m[1] * n1[1]);
    return [p[0] + m[0] * k, p[1] + m[1] * k];
  });
};
const norm = ([x, y]) => { const l = Math.hypot(x, y) || 1; return [x / l, y / l]; };

/** evenly spaced positions from a to b, about `step` apart, skipping any within `skip` of the given centres */
export const spaced = (a, b, step, skipAt = [], skip = 0) => {
  const n = Math.max(1, Math.round((b - a) / step));
  return Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n).filter((v) => skipAt.every((c) => Math.abs(v - c) > skip));
};
/** edge-detail positions on all four sides of the frame channel, as {x, y, side, k} (k = index along its side) */
export const edgeSlots = (W, H, step, inset = 52, skip = 14) => {
  const out = [];
  spaced(inset, W - inset, step, [W / 2], skip).forEach((x, k) => out.push({ x, y: FRAME_MID, side: "t", k }, { x, y: H - FRAME_MID, side: "b", k }));
  spaced(inset, H - inset, step, [H / 2], skip).forEach((y, k) => out.push({ x: FRAME_MID, y, side: "l", k }, { x: W - FRAME_MID, y, side: "r", k }));
  return out;
};
/** move a list of items by (dx, dy), optionally rotating by a (radians) about the origin first */
export const place = (items, dx, dy, a = 0) => {
  const c = Math.cos(a), s = Math.sin(a);
  return items.map((it) => ({ ...it, ops: it.ops.map((o) => [o[0], ...o.slice(1).flatMap((_, i, arr) => (i % 2 ? [] : [arr[i] * c - arr[i + 1] * s + dx, arr[i] * s + arr[i + 1] * c + dy]))]) }));
};
/** the four sides' rotation for side-aware edge items drawn pointing "inward" along +y */
export const SIDE_ANGLE = { t: 0, b: Math.PI, l: -Math.PI / 2, r: Math.PI / 2 };

/** mid-points of the four frame sides with their inward rotation */
export const midSides = (W, H) => [[W / 2, FRAME_MID, 0], [W / 2, H - FRAME_MID, Math.PI], [FRAME_MID, H / 2, -Math.PI / 2], [W - FRAME_MID, H / 2, Math.PI / 2]];

/** frame line runs: the four straight sides from `gap` past each corner, at inset d */
export const sideRuns = (W, H, d, gap) => [
  [[gap, d], [W - gap, d]], [[gap, H - d], [W - gap, H - d]], [[d, gap], [d, H - gap]], [[W - d, gap], [W - d, H - gap]]];

/** convert a page-point drawing (top-left corner, page coords) into corner-piece units */
export const toCorner = (items) => items.map((it) => ({
  ...it, w: it.w !== undefined ? it.w / CORNER.scale : undefined,
  ops: it.ops.map((o) => [o[0], ...o.slice(1).map((v) => (v - CORNER.at) / CORNER.scale)]),
}));

/** seeded scatter of n points in a rectangle, optionally rejecting by a predicate */
export const scatter = (rnd, n, x0, y0, x1, y1, keep = () => true) => {
  const out = [];
  for (let tries = 0; out.length < n && tries < n * 20; tries++) {
    const p = [x0 + rnd() * (x1 - x0), y0 + rnd() * (y1 - y0)];
    if (keep(p)) out.push(p);
  }
  return out;
};
