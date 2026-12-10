// Shared pieces for subclass expansions (spec §9.3: an expansion overrides only accent, sigil and ornament).
// Every expansion sigil sits in the same ring pair as the class sigils (2.4 + 0.9 units), and every ornament keeps the
// 60 x 20 footprint centred on (30, 10). Sigils: 100 x 100 at 0.36 pt/unit (strokes >= 0.84 units); ornaments: 0.6 (>= 0.5).
import { TAU, blob, deg, disc, dotArc, fillPoly, hatch, polar, polyLine, ringLine, seg, tickRing } from "./common.mjs";

/** the shared seal: outer and inner ring, plus a tick ring in ink mode (S5 richer ink) */
export const seal = (ink) => [ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : [])];
/** ornament side hairlines and end dots, the frame every ornament sits in */
export const flank = (ink, x0 = 9, x1 = 51) => [seg([[2.5, 10], [x0, 10]], 0.6), seg([[x1, 10], [57.5, 10]], 0.6), ...(ink ? [disc(2.5, 10, 0.9, "ink"), disc(57.5, 10, 0.9, "ink")] : [])];
/** a leaf: base at (x, y), length L, half-width w, pointing at angle a */
export const leafPts = (x, y, L, w, a) => {
  const dx = Math.cos(a), dy = Math.sin(a), n = 9, left = [], right = [];
  for (let i = 0; i <= n; i++) { const t = i / n, h = w * Math.sin(Math.PI * Math.pow(t, 0.8)), px = x + dx * L * t, py = y + dy * L * t; left.push([px - dy * h, py + dx * h]); right.push([px + dy * h, py - dx * h]); }
  return [...left, ...right.reverse().slice(1, -1)];
};
/** solid shape in colour; in ink a white fill, hatching and an outline (richer line work instead of a flat fill) */
export const solid = (pts, ink, { angle = 45, gap = 2.4, w = 0.9, outline = 1, tone = "accent" } = {}) => ink
  ? [fillPoly(pts, "paper"), hatch(pts, angle, gap, w, "mid"), polyLine(pts, outline, "ink", 1, true)]
  : [fillPoly(pts, tone)];
/** capsule (rounded bar) from p to q with radius r, as a polygon */
export const capsule = ([x0, y0], [x1, y1], r, n = 8) => {
  const a = Math.atan2(y1 - y0, x1 - x0), cap = (x, y, from) => Array.from({ length: n + 1 }, (_, i) => polar(x, y, r, from + (Math.PI * i) / n));
  return [...cap(x1, y1, a - Math.PI / 2), ...cap(x0, y0, a + Math.PI / 2)];
};
/** flame: a tongue rising from (cx, by), height h, half-width w, leaning by `lean` */
export const flamePts = (cx, by, h, w, lean = 0) => [[cx, by], [cx - w * 0.9, by - h * 0.18], [cx - w, by - h * 0.42], [cx - w * 0.55, by - h * 0.7], [cx + lean, by - h],
  [cx + w * 0.25, by - h * 0.72], [cx + w * 0.8, by - h * 0.55], [cx + w, by - h * 0.3], [cx + w * 0.75, by - h * 0.1]];
export const flame = (cx, by, h, w, tone, seed, lean = 0) => blob(flamePts(cx, by, h, w, lean), seed, tone, 0, 1, 0.05);
export const dottedRing = (r, n = 40) => dotArc(50, 50, r, 0, TAU * ((n - 1) / n), n, 0.55, "ink");
export { deg, polar };
