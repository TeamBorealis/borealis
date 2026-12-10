// Warlock: the pact. Thorned lines and chain links in the frame, a thorned tendril curling out of each corner, a chain
// over the header, a sealed (closed and stitched) eye inside a pact circle of tick marks as the sigil, and thorned
// vines and smoke around a great sealed circle behind the sheet. Tick marks stand in for runes: no alphabets, no
// occult or religious symbols. The INT sigil owns the open eye; the Warlock's eye is always shut.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, blob, deg, disc, dotArc, dots, edgeSlots, ellipseLine, fillPoly, hatch, line,
  midSides, pen, place, polar, polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "warlock", name: "Warlock", accent: "#5B3A7A", wash: "#3F5A55", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Warlock"] },
  motif: "Thorned tendrils, chain links, a sealed eye in a pact circle",
};

/** thorns along a polyline: small triangles every `step`, on side s (+1 left of travel, -1 right, 0 alternating) */
const thorns = (pts, step, size, s, tone) => {
  const out = []; let carry = 0, k = 0;
  for (let i = 1; i < pts.length; i++) {
    const [x0, y0] = pts[i - 1], [x1, y1] = pts[i], len = Math.hypot(x1 - x0, y1 - y0), ux = (x1 - x0) / len, uy = (y1 - y0) / len;
    for (let t = carry; t < len; t += step, k++) {
      const side = s || (k % 2 ? 1 : -1), bx = x0 + ux * t, by = y0 + uy * t, nx = -uy * side, ny = ux * side;
      out.push([[bx - ux * size * 0.6, by - uy * size * 0.6], [bx + nx * size * 1.4 + ux * size * 0.5, by + ny * size * 1.4 + uy * size * 0.5], [bx + ux * size * 0.6, by + uy * size * 0.6]]);
      carry = t + step - len;
    }
  }
  return out.map((p) => fillPoly(p, tone));
};
/** a chain of links along x from x0, every link alternating flat (ellipse) and edge-on (bar) */
const chain = (x0, y, n, len, w, tone, alpha = 1) => Array.from({ length: n }, (_, i) => (i % 2 === 0
  ? ellipseLine(x0 + i * len * 0.75, y, len / 2, len * 0.28, 0, w, tone, alpha) : seg([[x0 + i * len * 0.75 - len * 0.32, y], [x0 + i * len * 0.75 + len * 0.32, y]], w * 1.8, tone, alpha)));
/** sealed eye: an almond lid, lashes along the shut seam and stitches across it */
const sealedEye = (cx, cy, hw, hh, ink, w = 2.2) => {
  const top = Array.from({ length: 21 }, (_, i) => { const t = i / 20, x = cx - hw + 2 * hw * t; return [x, cy - hh * Math.sin(Math.PI * t)]; });
  const seam = Array.from({ length: 21 }, (_, i) => { const t = i / 20, x = cx + hw - 2 * hw * t; return [x, cy + hh * 0.25 * Math.sin(Math.PI * t)]; });
  const lid = [...top, ...seam.slice(1, -1)];
  const lashes = [0.2, 0.35, 0.5, 0.65, 0.8].map((t) => { const x = cx - hw + 2 * hw * t, y = cy + hh * 0.25 * Math.sin(Math.PI * t); return [[x, y + w * 0.4], [x + (t - 0.5) * hw * 0.25, y + hh * 0.55]]; });
  const stitches = [0.32, 0.5, 0.68].map((t) => { const x = cx - hw + 2 * hw * t, y = cy + hh * 0.25 * Math.sin(Math.PI * t); return [[x - hh * 0.22, y - hh * 0.32], [x + hh * 0.22, y + hh * 0.32]]; });
  return [ink ? fillPoly(lid, "paper") : fillPoly(lid, "accent"), ...(ink ? [hatch(lid, 20, Math.max(1.2, hh * 0.18), Math.max(0.5, w * 0.4), "mid")] : []),
    polyLine(top, w, "ink"), line(seam, w * 0.9, "ink", 0, 0), strokes(lashes, w * 0.55, "ink"), strokes(stitches, w * 0.6, ink ? "ink" : "paper")];
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 511 + i, 0.3)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.45, "ink", 521 + i, 0.25)));
  for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN, 46)) { // small thorns on the inner line, pointing in
    const horiz = y0 === y1, inward = horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? -1 : 1);
    out.push(...thorns([[x0, y0], [x1, y1]], ink ? 9 : 18, 0.9, horiz ? inward : inward, "ink"));
  }
  if (ink) sideRuns(W, H, FRAME_OUT, 46).forEach((r) => out.push(...thorns(r, 18, 0.8, 0, "ink")));
  for (const [x, y, a] of midSides(W, H)) // two interlocked links
    out.push(...place([ellipseLine(-2.6, 0, 3.6, 2.1, 0, 0.9, "paper"), ellipseLine(2.6, 0, 3.6, 2.1, 0, 0.9, "paper"), ellipseLine(-2.6, 0, 3.6, 2.1, 0, 0.6, "ink"), ellipseLine(2.6, 0, 3.6, 2.1, 0, 0.6, ink ? "ink" : "accent"),
      ...(ink ? [dots([[-7.6, 0], [7.6, 0]], 0.5, "ink")] : [])], x, y, a));
  return out;
};

const corner = (ink) => () => {
  const curl = Array.from({ length: 30 }, (_, i) => { const t = i / 29; return polar(31, 31, 9 * (1 - 0.7 * t), deg(225) + t * deg(400)); });
  const vine = [[19, 19], [22, 22], [26, 25.4], ...curl.slice(2)];
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.0), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.45), seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.0), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.45),
    pen(vine, 1.6, 531, "ink", 0.6, 0.2), ...thorns(vine.slice(0, 14), 3.4, 0.9, 0, ink ? "ink" : "accent"),
    ...chain(33, 20.5, 3, 5, 0.6, ink ? "ink" : "accent").map((it) => it), ...place(chain(0, 0, 3, 5, 0.6, ink ? "ink" : "accent"), 20.5, 33, Math.PI / 2),
    disc(19, 19, 3.2, "paper"), ringLine(19, 19, 2.6, 0.7), disc(19, 19, 1.2, "accent"),
  ]);
};

const band = (ink) => () => [
  ...chain(70, 7, 21, 10, 0.4, "ink", 0.32), ...chain(332, 7, 21, 10, 0.4, "ink", 0.32),
  ...(ink ? [dotArc(306, 8, 6.8, deg(200), deg(340), 9, 0.4, "ink", 0.35)] : []),
  ...sealedEye(306, 8, 8, 4, ink, 0.8).map((it) => ({ ...it, alpha: 0.4 })),
];

const sigil = (ink) => () => [
  ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []),
  ringLine(50, 50, 33, 1.3), ringLine(50, 50, 26, 0.9), // the pact circle, with irregular tick marks for runes
  strokes(Array.from({ length: 24 }, (_, i) => { const a = (i * TAU) / 24, k = i % 3; return k === 0 ? [polar(50, 50, 27, a), polar(50, 50, 32, a)] : k === 1 ? [polar(50, 50, 27.5, a - 0.05), polar(50, 50, 31.5, a + 0.05)] : [polar(50, 50, 29.5, a - 0.06), polar(50, 50, 29.5, a + 0.06)]; }), 0.9, ink ? "ink" : "accent"),
  ...sealedEye(50, 51, 17, 10, ink, 2.2),
  ...[deg(-90), deg(30), deg(150)].map((a) => fillPoly([polar(50, 50, 33.6, a - 0.08), polar(50, 50, 39, a), polar(50, 50, 33.6, a + 0.08)], ink ? "ink" : "accent")),
];

const mark = (ink) => () => sealedEye(5, 4.6, 4.4, 2.8, ink, 0.9);

const ornament = (ink) => () => [
  seg([[2.5, 10], [13, 10]], 0.6), seg([[47, 10], [57.5, 10]], 0.6), ...thorns([[3, 10], [13, 10]], 4.5, 0.9, -1, "ink"), ...thorns([[47, 10], [57, 10]], 4.5, 0.9, -1, "ink"),
  ellipseLine(18.5, 10, 5, 3, 0, 0.9), seg([[23.5, 10], [26.5, 10]], 1.8), ellipseLine(30, 10, 5, 3, 0, 1.1, ink ? "ink" : "accent"), seg([[33.5, 10], [36.5, 10]], 1.8), ellipseLine(41.5, 10, 5, 3, 0, 0.9),
  ...(ink ? [disc(30, 10, 1, "ink")] : []),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 24).map((s) => ({
  x: s.x, y: s.y, items: place(s.k % 2 === 0 ? [fillPoly([[-1.3, -1.6], [0, 2.4], [1.3, -1.6]], "accent"), ...(ink ? [polyLine([[-2, -2.4], [0, 3.3], [2, -2.4]], 0.3, "ink", 1, true)] : [])] : [disc(0, 0, 0.7, "ink")], s.x, s.y, SIDE_ANGLE[s.side]),
}));

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 29 + H), cx = W / 2, cy = H * 0.46, R = Math.min(W, H) * 0.34;
  // smoke: long soft wisps drifting up from the circle
  for (let i = 0; i < 6; i++) {
    const x0 = CLIP_IN + r() * (W - 2 * CLIP_IN), spine = Array.from({ length: 14 }, (_, k) => [x0 + 50 * Math.sin(k / 2.2 + i), H - 40 - k * 50]);
    const wisp = [...spine.map(([x, y], k) => [x - 14 - 10 * Math.sin(k), y]), ...spine.map(([x, y], k) => [x + 14 + 8 * Math.cos(k), y]).reverse()];
    out.push(ink ? hatch(wisp, 75, 3.2, 0.45, "mid") : blob(wisp, 541 + i, i % 2 ? "wash" : "accent", 2, 0.22, 0.6));
  }
  // the sealed circle
  out.push(ink ? hatch(Array.from({ length: 40 }, (_, i) => polar(cx, cy, R, (i * TAU) / 40)), 45, 3, 0.45, "mid") : disc(cx, cy, R, "wash", 0.3),
    ringLine(cx, cy, R, 1.6, A), ringLine(cx, cy, R - 14, 0.8, A), ringLine(cx, cy, R * 0.55, 0.6, A),
    strokes(Array.from({ length: 60 }, (_, i) => { const a = (i * TAU) / 60, k = i % 4; return k === 3 ? [polar(cx, cy, R - 7, a - 0.03), polar(cx, cy, R - 7, a + 0.03)] : [polar(cx, cy, R - 12, a), polar(cx, cy, R - (k ? 4 : 2), a)]; }), 0.8, A),
    ...sealedEye(cx, cy, R * 0.42, R * 0.24, ink, 2.4).map((it) => (it.fill === "accent" ? { ...it, alpha: 0.6 } : it.stroke === "ink" ? { ...it, stroke: A } : it.fill === "ink" ? { ...it, fill: A } : it))); // background keeps its own tones
  // thorned vines winding round it from the bottom corners
  for (const s of [-1, 1]) {
    const vine = Array.from({ length: 50 }, (_, k) => { const t = k / 49, a = deg(s > 0 ? 100 : 80) - s * t * deg(250); return polar(cx, cy, R + 24 + 26 * Math.sin(t * 9), a); });
    const root = [[cx + s * (W / 2 - CLIP_IN - 10), H - CLIP_IN - 10], [cx + s * R * 0.9, H * 0.86], vine[0]];
    out.push(pen([...root, ...vine.slice(1)], 3.2, 551 + (s > 0 ? 1 : 0), A, 0.5, 0.6), ...thorns([...root, ...vine], 14, 2.6, 0, A));
  }
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Smoke grain.
const texture = () => () => ({ w: 44, h: 44, items: [
  line([[5, 14], [8, 10], [12, 11], [13, 7]], 0.3, "light", 0, 0, 0.3), line([[28, 36], [31, 32], [35, 33]], 0.3, "light", 0, 0, 0.3), disc(36, 12, 0.45, "accent", 0.07), disc(14, 32, 0.35, "wash", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
