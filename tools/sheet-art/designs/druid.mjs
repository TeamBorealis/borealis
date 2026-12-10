// Druid: growth. Vines and roots curling out of the corners, leaf pairs mid-side, a leafy vine over the header, an oak
// leaf inside a spiral as the sigil, and branches with leaves rising from the bottom behind the sheet.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, deg, disc, dots, edgeSlots, fillPoly, hatch, line, midSides, mirrorDiag,
  pen, place, polar, polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";
import { leafPts } from "./expansion-kit.mjs";

export const design = {
  key: "druid", name: "Druid", accent: "#4E6B32", wash: "#6B5A35", maxOpacity: 0.25, inkMaxOpacity: 0.16,
  match: { classNames: ["Druid"] },
  motif: "Vines and roots, leaf pairs, an oak leaf in a spiral, rising branches",
};

/** a leaf as a filled shape (colour) or outline + midrib (ink) */
const leaf = (x, y, L, w, a, ink, tone = "accent", alpha = 1, minW = 0.3) => {
  const p = leafPts(x, y, L, w, a);
  return ink ? [fillPoly(p, "paper", alpha), polyLine(p, Math.max(minW, w * 0.18), "ink", alpha, true), seg([[x, y], polar(x, y, L * 0.85, a)], Math.max(minW, w * 0.12), "ink", alpha)] : [fillPoly(p, tone, alpha)];
};
/** lobed oak leaf along an axis from base (x, y) at angle a */
const oakPts = (x, y, L, w, a, lobes = 4) => {
  const dx = Math.cos(a), dy = Math.sin(a), left = [], right = [];
  for (let i = 0; i <= 40; i++) {
    const t = i / 40, env = w * Math.sin(Math.PI * Math.pow(t, 0.85)), h = env * (0.68 + 0.32 * Math.cos(lobes * TAU * t + 0.6));
    const px = x + dx * L * t, py = y + dy * L * t; left.push([px - dy * h, py + dx * h]); right.push([px + dy * h, py - dx * h]);
  }
  return [...left, ...right.reverse().slice(1, -1)];
};
/** tendril: a curl that tightens, as centreline points */
const tendril = (x, y, r0, turns, a0, dir = 1) => Array.from({ length: 22 }, (_, i) => { const t = i / 21; return polar(x, y, r0 * (1 - 0.75 * t), a0 + dir * t * turns * TAU); });

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 211 + i, 0.35)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.45, "ink", 221 + i, 0.3)));
  if (ink) for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, 23, 46)) { // a winding vine hairline through the channel
    const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, n = Math.round(len / 4);
    out.push(line(Array.from({ length: n + 1 }, (_, i) => { const t = (len * i) / n, o = 1.6 * Math.sin(t / 9); return horiz ? [x0 + t, y0 + o] : [x0 + o, y0 + t]; }), 0.3, "ink", 0, 0));
  }
  for (const [x, y, a] of midSides(W, H)) // a leaf pair springing from a bud
    out.push(...place([...leaf(0.6, 0, 7, 2.2, deg(-25), ink), ...leaf(-0.6, 0, 7, 2.2, deg(205), ink), disc(0, 0, 1.4, ink ? "ink" : "accent")], x, y, a));
  return out;
};

const corner = (ink) => () => {
  const half = [
    pen([[21, 21], [27, 23.5], [32, 26], [36, 30.5], ...tendril(33.5, 33, 3.4, 1.1, deg(-20)).slice(1)], 1.5, 231, "ink", 0.7, 0.2),
    ...leaf(27, 23.5, 8, 2.6, deg(-40), ink, "accent", 1, 0.32), ...leaf(32.5, 27, 7, 2.2, deg(40), ink, "accent", 1, 0.32),
    pen([[21, 21], [25, 28], [26.5, 33]], 0.9, 232, "ink", 0.8, 0.3), // a root
  ];
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.0), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.45), seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.0), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.45),
    ...half, ...mirrorDiag(half), disc(21, 21, 4.4, "paper"), ringLine(21, 21, 3.8, 0.6), disc(21, 21, 2.2, "accent"),
    ...(ink ? [dots([[38, 23], [23, 38], [36, 36]], 0.5, "ink")] : []),
  ]);
};

const band = (ink) => () => {
  const y = (x) => 8 + 2.4 * Math.sin(x / 38);
  const vine = Array.from({ length: 61 }, (_, i) => { const x = 64 + (484 * i) / 60; return [x, y(x)]; }), out = [line(vine, 0.4, "ink", 0, 0, 0.35)];
  for (let x = 74, k = 0; x < 540; x += 22, k++) {
    if (Math.abs(x - 306) < 18) continue;
    out.push(...leaf(x, y(x), 5.4, 1.7, deg(k % 2 ? 40 : -40) + (k % 2 ? 0 : 0), ink, "accent", 0.4).map((it) => ({ ...it, alpha: Math.min(it.alpha ?? 1, 0.4) })));
  }
  out.push(...leaf(306, 9, 6.5, 2.4, deg(-60), ink, "accent", 0.45), ...leaf(306, 9, 6.5, 2.4, deg(-120), ink, "accent", 0.45), disc(306, 9.6, 1.6, ink ? "ink" : "accent", 0.45));
  return out;
};

const sigil = (ink) => () => {
  const spiral = Array.from({ length: 60 }, (_, i) => { const t = i / 59; return polar(50, 50, 36 - 9 * t, deg(110) + t * deg(300)); });
  const oak = oakPts(43, 72, 44, 13, deg(-62));
  return [ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []),
    pen(spiral, 3.2, 241, ink ? "ink" : "accent", 0.85, 0.15),
    ...(ink ? [fillPoly(oak, "paper"), hatch(oak, 20, 2.4, 0.9, "mid"), polyLine(oak, 1.2, "ink", 1, true)] : [fillPoly(oak, "accent"), polyLine(oak, 1, "ink", 1, true)]),
    seg([[40, 79], polar(43, 72, 40, deg(-62))], 1.2, ink ? "ink" : "paper"),
    ...[0.3, 0.5, 0.7].flatMap((t) => { const p = polar(43, 72, 44 * t, deg(-62)); return [seg([p, polar(...p, 8, deg(-62 - 50))], 0.9, ink ? "ink" : "paper"), seg([p, polar(...p, 8, deg(-62 + 50))], 0.9, ink ? "ink" : "paper")]; }),
    disc(64, 74, 3.2, ink ? "ink" : "accent"), fillPoly([[60.6, 72.6], [67.4, 72.6], [66.4, 70], [61.6, 70]], "ink")]; // an acorn at the spiral's end
};

const mark = (ink) => () => [...leaf(2, 8, 8.4, 2.6, deg(-45), ink, "accent", 1, 0.5), seg([[1.2, 8.8], [2.4, 7.6]], 0.6)];

const ornament = (ink) => () => [
  line([[2.5, 11], [16, 10], [30, 11.4], [44, 10], [57.5, 11]], 0.7),
  ...[[16, 10, 7, 2.2, -150], [19, 10.4, 6, 2, -30], [44, 10, 7, 2.2, -30], [41, 10.4, 6, 2, -150]].flatMap(([x, y, L, w, a]) => leaf(x, y, L, w, deg(a), ink, "accent", 1, 0.5)),
  disc(30, 12.6, 3, ink ? "ink" : "accent"), fillPoly([[26.8, 11.4], [33.2, 11.4], [32.4, 9], [27.6, 9]], ink ? "mid" : "ink"), seg([[30, 9], [30, 7.4]], 0.7),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 28).map((s) => ({
  x: s.x, y: s.y, items: place(s.k % 2 === 0 ? [...leaf(0, 1.4, 3.6, 1.2, deg(-60), ink), ...leaf(0, 1.4, 3.6, 1.2, deg(-120), ink)] : [disc(0, 0, 0.8, "accent")], s.x, s.y, SIDE_ANGLE[s.side] + Math.PI),
}));

/** a seeded branch: returns line items and leaf anchor points */
function branch(x, y, a, len, w, depth, r, out, tips) {
  const bend = (r() - 0.5) * 0.5, mid = polar(x, y, len * 0.5, a + bend * 0.5), end = polar(x, y, len, a + bend);
  out.push(pen([[x, y], mid, end], w, Math.floor(r() * 1e6), "ink", 0.3, 0.6));
  if (depth === 0 || len < 20) { tips.push([...end, a + bend]); return; }
  for (const s of [-1, 1]) if (r() > 0.15) branch(...end, a + bend + s * (0.35 + r() * 0.35), len * (0.62 + r() * 0.15), w * 0.62, depth - 1, r, out, tips);
}

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 17 + H), trunks = [], tips = [];
  const canopy = [[W * 0.22, H * 0.42, 150], [W * 0.66, H * 0.3, 175], [W * 0.88, H * 0.55, 120]];
  for (const [cx, cy, rr] of canopy) {
    const blob = Array.from({ length: 28 }, (_, i) => polar(cx, cy, rr * (0.82 + 0.18 * Math.sin(i * 1.7 + cx)), (i * TAU) / 28));
    out.push(ink ? hatch(blob, 55, 3.4, 0.45, "mid") : fillPoly(blob, "wash", 0.3));
  }
  const ground = [[0, H], ...Array.from({ length: 30 }, (_, i) => [(W * i) / 29, H - 70 - 18 * Math.sin(i / 3.2)]), [W, H]];
  out.push(ink ? hatch(ground, -20, 2.6, 0.45, "mid") : fillPoly(ground, "accent", 0.32));
  [[W * 0.24, -1.5, 160, 10], [W * 0.62, -1.62, 190, 12], [W * 0.88, -1.75, 130, 8]].forEach(([x, a, len, w]) => branch(x, H - 60, a, len, w, 4, r, trunks, tips));
  out.push(...trunks.map((it) => ({ ...it, fill: A })));
  for (const [x, y, a] of tips) for (const d of [-0.7, 0, 0.7]) {
    const p = leafPts(x, y, 26 + r() * 12, 7.5, a + d);
    out.push(ink ? polyLine(p, 0.6, "ink", 1, true) : fillPoly(p, A), seg([[x, y], polar(x, y, 24, a + d)], 0.5, ink ? "ink" : "paper"));
  }
  // roots spreading under the ground line and a few falling leaves
  for (let i = 0; i < 6; i++) { const x = CLIP_IN + 40 + r() * (W - 140); out.push(pen([[x, H - 62], [x + 20 - r() * 40, H - 46], [x + 30 - r() * 60, H - 34]], 2, 300 + i, A, 0.8, 0.5)); }
  for (let i = 0; i < 9; i++) { const x = CLIP_IN + r() * (W - 2 * CLIP_IN), y = CLIP_IN + r() * H * 0.55; const p = leafPts(x, y, 12, 3.5, r() * TAU); out.push(ink ? polyLine(p, 0.5, "ink", 1, true) : fillPoly(p, A)); }
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Leaf-vein grain.
const texture = () => () => ({ w: 48, h: 48, items: [
  line([[6, 30], [12, 24], [16, 22]], 0.3, "light", 0, 0, 0.3), seg([[12, 24], [10, 20]], 0.3, "light", 0.3), line([[30, 10], [36, 8], [42, 9]], 0.3, "light", 0, 0, 0.3),
  disc(38, 38, 0.45, "accent", 0.07), disc(20, 6, 0.35, "wash", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});

