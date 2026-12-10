// Paladin: oaths and banners. Heraldic bands with stippled (gold) channels in ink, a round-bottomed shield with a small
// sun at each corner, winged discs mid-side, a ribbon banner over the header, a winged sun over a round-bottomed shield
// as the sigil, and hanging swallowtail banners around a full sunburst behind the sheet. Distinct from the Fighter
// (no heater shield, no rivets) and the Cleric (no quarter sunbursts, no arches). Generic heraldic shapes only.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, deg, disc, dots, edgeSlots, fillPoly, hatch, line, midSides, pen,
  place, polar, polyLine, ray, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "paladin", name: "Paladin", accent: "#2F4F8F", wash: "#8C6B2E", maxOpacity: 0.23, inkMaxOpacity: 0.16,
  match: { classNames: ["Paladin"] },
  motif: "Heraldic bands, round-bottomed shields, winged suns, swallowtail banners",
};

/** round-bottomed shield: straight top and sides, a semicircular foot */
const shieldPts = (cx, top, hw, h) => [[cx - hw, top], [cx + hw, top], [cx + hw, top + h - hw],
  ...Array.from({ length: 13 }, (_, i) => polar(cx, top + h - hw, hw, (Math.PI * (i + 1)) / 14)), [cx - hw, top + h - hw]];
/** a wing of n feathers spreading from (x, y) towards side s (+1 right, -1 left), longest on top */
const wing = (x, y, s, L, n, w, tone, seed, alpha = 1) => Array.from({ length: n }, (_, i) => {
  const a = s > 0 ? deg(-18 + i * 17) : deg(198 - i * 17), len = L * (1 - i * 0.16);
  return pen([[x, y], polar(x, y, len * 0.6, a - s * 0.08), polar(x, y, len, a)], w * (1 - i * 0.1), seed + i, tone, 0.75, 0, alpha);
});

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.3, "ink", 311 + i, 0.2)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.5, "ink", 321 + i, 0.2)));
  if (ink) for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, 23, 46)) { // heraldic stipple (the convention for gold) in the channel
    const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, pts = [];
    for (let t = 0; t <= len; t += 2.6) for (const o of [-1.3, 1.3]) pts.push(horiz ? [x0 + t + (o > 0 ? 1.3 : 0), y0 + o] : [x0 + o, y0 + t + (o > 0 ? 1.3 : 0)]);
    out.push(strokes(pts.map(([x, y]) => [[x, y], [x + 0.05, y]]), 0.6, "ink")); // round-capped near-zero strokes print as dots, at a quarter of the bytes
  }
  for (const [x, y, a] of midSides(W, H)) // winged disc
    out.push(...place([disc(0, 0, 3.2, "paper"), ...wing(1.6, 0, 1, 7, 3, 1.3, "ink", 331), ...wing(-1.6, 0, -1, 7, 3, 1.3, "ink", 334), disc(0, 0, 2.1, "accent"),
      ...(ink ? [ringLine(0, 0, 2.9, 0.3)] : [])], x, y, a + Math.PI / 2));
  return out;
};

const corner = (ink) => () => {
  const sh = shieldPts(24, 16, 7.4, 18);
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.3), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.5), seg([[FRAME_OUT, 34], [FRAME_OUT, 40.5]], 1.3), seg([[FRAME_IN, 36], [FRAME_IN, 40.5]], 0.5),
    pen([[31, 21], [35, 22.4], [38.5, 21.2]], 1.6, 341, ink ? "ink" : "accent", 0.7, 0), pen([[22, 34.5], [23.4, 37], [22.2, 39]], 1.4, 342, ink ? "ink" : "accent", 0.7, 0), // ribbon tails
    fillPoly(sh, "paper"), ...(ink ? [hatch(sh, 90, 1.1, 0.32, "mid")] : []), polyLine(sh, 0.8, "ink", 1, true),
    disc(24, 24.6, 2.4, ink ? "ink" : "accent"), ...Array.from({ length: 8 }, (_, i) => fillPoly(ray(24, 24.6, (i * TAU) / 8, 3, 4.8, 0.16), ink ? "ink" : "accent")),
  ]);
};

const band = (ink) => () => {
  const y = (x) => 7.5 + 1.6 * Math.sin((x - 64) / 60);
  const top = Array.from({ length: 41 }, (_, i) => { const x = 74 + (464 * i) / 40; return [x, y(x) - 3]; }), bot = top.map(([x, v]) => [x, v + 6]).reverse();
  const fold = (x, s) => [[x, y(x) - 3], [x - s * 10, y(x) - 2], [x - s * 6, y(x) + 0.6], [x - s * 10, y(x) + 4], [x, y(x) + 3]];
  return [...(ink ? [] : [fillPoly([...top, ...bot], "accent", 0.12)]), polyLine([...top, ...bot], 0.35, "ink", 0.35, true),
    polyLine(fold(74, 1), 0.35, "ink", 0.35, true), polyLine(fold(538, -1), 0.35, "ink", 0.35, true),
    ...(ink ? [strokes(Array.from({ length: 30 }, (_, i) => { const x = 90 + i * 15; return [[x, y(x) - 2], [x + 4, y(x) + 2]]; }), 0.3, "mid", 0.35)] : []),
    disc(306, 9.5, 6, "paper"), ...wing(308.5, 9.5, 1, 11, 3, 1.4, ink ? "ink" : "accent", 351, 0.42), ...wing(303.5, 9.5, -1, 11, 3, 1.4, ink ? "ink" : "accent", 354, 0.42),
    disc(306, 9.5, 2.6, ink ? "mid" : "accent", 0.45)];
};

const sigil = (ink) => () => {
  const sh = shieldPts(50, 50, 15, 34), pale = [[45, 50], [55, 50], [55, 81.5], [45, 81.5]];
  return [ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []),
    ...wing(56, 34, 1, 28, 4, 4, "ink", 361), ...wing(44, 34, -1, 28, 4, 4, "ink", 365),
    ...(ink ? [hatch(sh, 0, 2.4, 0.9, "mid")] : [fillPoly(sh, "paper")]), ...(ink ? [fillPoly(pale, "paper"), hatch(pale, 90, 2, 0.9, "ink")] : [fillPoly(pale, "accent")]),
    polyLine(sh, 2.4, "ink", 1, true),
    disc(50, 33, 10, "paper"), ...Array.from({ length: 12 }, (_, i) => fillPoly(ray(50, 33, (i * TAU) / 12 + deg(15), 9.4, i % 2 ? 12.5 : 15, 0.13), ink ? "ink" : "accent")),
    disc(50, 33, 7.4, ink ? "ink" : "accent"), ringLine(50, 33, 7.4, 1.1)];
};

const mark = (ink) => () => { const sh = shieldPts(5, 1.4, 3.6, 8.2); return [fillPoly(sh, ink ? "paper" : "accent"), polyLine(sh, 0.55, "ink", 1, true), disc(5, 4.8, 1, ink ? "ink" : "paper")]; };

const ornament = (ink) => () => [
  seg([[2.5, 10], [15, 10]], 0.6), seg([[45, 10], [57.5, 10]], 0.6), ...(ink ? [dots([[17, 10], [43, 10]], 0.6, "ink")] : []),
  ...wing(32, 10, 1, 13, 3, 1.6, "ink", 371), ...wing(28, 10, -1, 13, 3, 1.6, "ink", 374),
  disc(30, 10, 4, "paper"), disc(30, 10, 3, ink ? "ink" : "accent"), ringLine(30, 10, 3.6, 0.6),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 26).map((s) => ({
  x: s.x, y: s.y, items: place(s.k % 2 === 0 ? [fillPoly([[0, -2.2], [1.5, 0], [0, 2.2], [-1.5, 0]], "accent"), ...(ink ? [polyLine([[0, -3.2], [2.3, 0], [0, 3.2], [-2.3, 0]], 0.3, "ink", 1, true)] : [])]
    : [disc(0, 0, 0.7, "ink")], s.x, s.y, SIDE_ANGLE[s.side]),
}));

/** a hanging swallowtail banner from a pole at (x, top), width w, length L, with fold lines */
const banner = (x, top, w, L, sway, ink, A) => {
  const edge = (u) => Array.from({ length: 21 }, (_, i) => { const t = i / 20; return [x + u * w + sway * Math.sin(t * 3), top + L * t]; });
  const left = edge(0), right = edge(1), tail = [[x + w + sway * Math.sin(3), top + L], [x + w * 0.5 + sway * Math.sin(3), top + L - w * 0.7], [x + sway * Math.sin(3), top + L]];
  const body = [...left, ...tail.slice(1, 2), ...right.slice().reverse()];
  return [ink ? hatch(body, 80, 3, 0.45, "mid") : fillPoly(body, "wash", 0.45),
    ...[0.33, 0.66].map((u) => line(edge(u), 0.6, A, 0, 0, 1)), polyLine(body, 0.9, A, 1, true), seg([[x - 14, top], [x + w + 14, top]], 2.2, A), disc(x - 14, top, 3.4, A), disc(x + w + 14, top, 3.4, A)];
};

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", cx = W / 2, cy = H * 0.36, r = rng(W * 19 + H);
  // a full sunburst: alternating long and short rays all round, a disc and rings
  for (let i = 0; i < 32; i++) {
    const a = (i * TAU) / 32, long = i % 2 === 0, p = ray(cx, cy, a, 62, long ? 330 : 230, long ? 0.05 : 0.035);
    out.push(ink ? polyLine(p, 0.45, "ink", 1, true) : fillPoly(p, long ? "wash" : "accent", long ? 0.4 : 0.3));
  }
  out.push(ink ? hatch(Array.from({ length: 30 }, (_, i) => polar(cx, cy, 52, (i * TAU) / 30)), 45, 2.4, 0.45, "mid") : disc(cx, cy, 52, "accent", 0.35),
    ringLine(cx, cy, 52, 1.2, A), ringLine(cx, cy, 60, 0.5, A), tickRing(cx, cy, 64, 70, 48, 0.4, A, 1, 0, 4, 74));
  out.push(...banner(W * 0.12, CLIP_IN + 40, 70, H * 0.5, 6, ink, A), ...banner(W * 0.88 - 70, CLIP_IN + 40, 70, H * 0.5, -6, ink, A));
  // a great winged shield low on the page
  const sh = shieldPts(cx, H * 0.6, 70, 170);
  out.push(...wing(cx + 40, H * 0.64, 1, 170, 5, 14, A, 381), ...wing(cx - 40, H * 0.64, -1, 170, 5, 14, A, 386));
  out.push(fillPoly(sh, "paper"), ink ? hatch(sh, 0, 3.2, 0.45, "mid") : fillPoly(sh, "wash", 0.3), polyLine(sh, 2.4, A, 1, true), polyLine(shieldPts(cx, H * 0.6 + 8, 62, 156), 0.7, A, 1, true));
  out.push(dots(Array.from({ length: 40 }, () => polar(cx, cy, 90 + r() * 220, r() * TAU)), 1.2, A));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Parchment.
const texture = () => () => ({ w: 46, h: 46, items: [
  line([[5, 12], [11, 10.5], [15, 12]], 0.3, "light", 0, 0, 0.3), line([[28, 33], [34, 34.5], [39, 33]], 0.3, "light", 0, 0, 0.3), disc(36, 9, 0.45, "wash", 0.07), disc(12, 36, 0.4, "accent", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
