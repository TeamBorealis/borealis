// Cleric: radiance and sanctuary geometry. Quarter sunbursts at the corners, radiant tick groups on the
// frame, an arcade with a small sun over the header, a sun rising inside an arched window as the sigil
// (no deity, no holy symbol), and tall nested arches under soft rays from above behind the sheet.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, archPts, arcLine, dashArc, deg, disc, dotArc, edgeSlots, fillPoly, hatch,
  line, midSides, place, polar, polyLine, ray, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "cleric", name: "Cleric", accent: "#A47A1E", wash: "#8A5A2B", maxOpacity: 0.28, inkMaxOpacity: 0.16,
  match: { classNames: ["Cleric"] },
  motif: "Rounded arches, radiant ticks, quarter sunbursts",
};

const half = (cx, cy, r, n = 20) => [...Array.from({ length: n }, (_, i) => polar(cx, cy, r, Math.PI + (Math.PI * i) / (n - 1)))];
/** small sun: disc, ring and n short rays (used by the ornament and band) */
const sun = (cx, cy, r, n, ink, alpha = 1) => [
  strokes(Array.from({ length: n }, (_, i) => { const a = (i * 2 * Math.PI) / n; return [polar(cx, cy, r * 1.25, a), polar(cx, cy, r * (i % 2 ? 1.55 : 1.8), a)]; }), Math.max(0.6, r * 0.12), ink ? "ink" : "accent", alpha),
  ringLine(cx, cy, r, Math.max(0.6, r * 0.14), "ink", alpha), disc(cx, cy, r * 0.6, "accent", alpha)];

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.1, "ink", 51 + i, 0.3)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.45, "ink", 61 + i, 0.25)));
  if (ink) { // arcade: tiny arches standing on the inner line, facing in
    const arcs = [];
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN, 46)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, n = Math.round(len / 7);
      const side = horiz ? (y0 < H / 2 ? "t" : "b") : (x0 < W / 2 ? "l" : "r"), a = SIDE_ANGLE[side];
      for (let k = 0; k <= n; k++) {
        const t = (len * k) / n, p = horiz ? [x0 + t, y0] : [x0, y0 + t];
        if (Math.abs((horiz ? p[0] - W / 2 : p[1] - H / 2)) < 12) continue;
        arcs.push(...place([arcLine(0, 0, 2.2, 0, Math.PI, 0.3, "ink", 1, 5)], p[0], p[1], a)[0].ops);
      }
    }
    out.push({ ops: arcs, stroke: "ink", w: 0.3, alpha: 1 }); // one compound path keeps the PDF small
  }
  for (const [x, y, a] of midSides(W, H)) // radiant tick group
    out.push(...place([disc(0, 0, 1.7, "accent"), ...[-50, -25, 0, 25, 50].map((d) => fillPoly(ray(0, 0, deg(90 + d), 2.8, d ? 5.4 : 7, 0.22), ink ? "ink" : "accent")),
      ...(ink ? [ringLine(0, 0, 1.7, 0.3)] : [])], x, y, a));
  return out;
};

const corner = (ink) => () => {
  const rays = Array.from({ length: 9 }, (_, i) => 15 + i * 7.5);
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.1), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.45),
    seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.1), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.45),
    ...rays.map((d, i) => (i % 2 === 0
      ? fillPoly(ray(20, 20, deg(d), 10.5, 27, 0.075), "accent")
      : ink ? polyLine(ray(20, 20, deg(d), 10.5, 20, 0.07), 0.3, "ink", 1, true) : fillPoly(ray(20, 20, deg(d), 10.5, 20, 0.07), "ink"))),
    ...rays.filter((_, i) => i % 2 === 0).map((d) => disc(...polar(20, 20, 29.2, deg(d)), 0.7, "accent")),
    arcLine(20, 20, 9.2, deg(4), deg(86), 0.4, ink ? "ink" : "accent"),
    ...(ink ? [dotArc(20, 20, 12.6, deg(10), deg(80), 10, 0.3), arcLine(20, 20, 7.6, deg(4), deg(86), 0.3)] : []),
    disc(20, 20, 6.2, "paper"), ringLine(20, 20, 5, 0.7), disc(20, 20, 3.4, "accent"),
  ]);
};

const band = (ink) => () => {
  const out = [], cx = 306;
  for (let x = 70; x <= 542; x += 18) {
    if (Math.abs(x - cx) < 40) continue;
    out.push(line(archPts(x - 5, x + 5, 13, 8.5, 10), 0.35, "ink", 0, 0, 0.35));
    if (ink) out.push(line(archPts(x - 3.4, x + 3.4, 13, 8.5, 8), 0.3, "mid", 0, 0, 0.35));
    out.push(disc(x, 10, 0.7, "accent", 0.45));
  }
  out.push(seg([[64, 13], [cx - 36, 13]], 0.35, "ink", 0.3), seg([[cx + 36, 13], [548, 13]], 0.35, "ink", 0.3));
  const angles = Array.from({ length: 11 }, (_, i) => deg(25 + i * 13));
  if (ink) out.push(strokes(angles.map((a, i) => [polar(cx, 8, 10, a), polar(cx, 8, i % 2 ? 24 : 34, a)]), 0.3, "ink", 0.3));
  else angles.forEach((a, i) => out.push(fillPoly(ray(cx, 8, a, 10, i % 2 ? 24 : 34, 0.03), "accent", 0.22)));
  out.push(ringLine(cx, 8, 7, 0.4, "accent", 0.45), disc(cx, 8, 4.4, "accent", 0.42));
  return out;
};

const sigil = (ink) => () => {
  const outer = archPts(31, 69, 76, 40), inner = archPts(34.5, 65.5, 76, 40);
  const rays = Array.from({ length: 9 }, (_, i) => deg(205 + i * 16.25));
  return [
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9),
    ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9), hatch(inner.slice(1, -1).concat([[65.5, 70], [34.5, 70]]), 90, 2.6, 0.9, "mid"), disc(50, 70, 12, "paper")] : []),
    line(outer, 2, "ink", 0, 0, 1, false), line(inner, 0.9, ink ? "ink" : "accent", 0, 0, 1, false),
    ...rays.map((a, i) => fillPoly(ray(50, 70, a, 12, Math.min(i % 2 ? 19 : 25, 13.2 / Math.max(0.05, Math.abs(Math.cos(a)))), 0.08), "accent")),
    fillPoly(half(50, 70, 9), "accent"), ringLine(50, 70, 9, 0, "ink", 0),
    seg([[31, 70], [69, 70]], 1.6), seg([[27, 80], [73, 80]], 1.3), seg([[33, 84.5], [67, 84.5]], 0.9),
    disc(22, 34, 1.7, "accent"), disc(78, 34, 1.7, "accent"), disc(19.5, 50, 1.1, "accent"), disc(80.5, 50, 1.1, "accent"),
  ].filter((it) => !(it.stroke && it.w === 0));
};

const mark = (ink) => () => [
  line(archPts(2.2, 7.8, 9, 5.2, 10), 0.55, "ink"), disc(5, 6.3, 1.15, "accent"), ...(ink ? [seg([[1.2, 9], [8.8, 9]], 0.47)] : []),
];

const ornament = (ink) => () => [
  seg([[3, 10], [10, 10]], 0.7), seg([[50, 10], [57, 10]], 0.7),
  line(archPts(12, 18, 14, 10, 10), 0.7, "ink"), line(archPts(42, 48, 14, 10, 10), 0.7, "ink"),
  disc(15, 10.6, 0.95, "accent"), disc(45, 10.6, 0.95, "accent"),
  ...(ink ? [seg([[11, 14], [19, 14]], 0.5), seg([[41, 14], [49, 14]], 0.5)] : []),
  ...sun(30, 10, 5.4, 12, ink),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 30).map((s) => ({
  x: s.x, y: s.y,
  items: place([disc(0, 0, 0.95, "accent"), strokes([[[0, 1.9], [0, 3.4]], [[0, -1.9], [0, -3.4]]], 0.35, ink ? "ink" : "accent"),
    ...(ink ? [ringLine(0, 0, 1.5, 0.3)] : [])], s.x, s.y, SIDE_ANGLE[s.side]),
}));

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 3 + H), cx = W / 2;
  // soft rays from above
  const ox = cx, oy = -170;
  for (let k = -7; k <= 7; k++) {
    const a = deg(90 + k * 5), h = deg(k % 2 ? 0.9 : 1.6), wedge = [[ox, oy], polar(ox, oy, 1200, a - h), polar(ox, oy, 1200, a + h)];
    out.push(ink ? strokes([[polar(ox, oy, 190, a - h * 0.6), polar(ox, oy, 1100, a - h * 0.6)], [polar(ox, oy, 190, a + h * 0.6), polar(ox, oy, 1100, a + h * 0.6)]], 0.45, "ink")
      : fillPoly(wedge, k % 2 ? "accent" : "wash", k % 2 ? 0.45 : 0.5));
  }
  // halo
  const hy = H * 0.22;
  out.push(ink ? hatch(Array.from({ length: 24 }, (_, i) => polar(cx, hy, 22, (i * 2 * Math.PI) / 24)), 45, 2.4, 0.35, "ink") : disc(cx, hy, 22, "wash", 0.6),
    ringLine(cx, hy, 30, 0.9, A), ringLine(cx, hy, 42, 0.45, A), dashArc(cx, hy, 58, 0, 2 * Math.PI, 3, 4, 0.5, A), tickRing(cx, hy, 46, 52, 36, 0.35, A, 1, 0, 3, 55));
  // three nested arches with capitals, standing on steps
  const base = H - 46;
  [[205, H * 0.4, 1.0], [165, H * 0.44, 0.6], [125, H * 0.48, 0.45]].forEach(([hw, spring, w], k) => {
    out.push(line(archPts(cx - hw, cx + hw, base, spring, 40), w, A, 0, 0, 1));
    if (k === 0) out.push(line(archPts(cx - hw + 7, cx + hw - 7, base, spring, 40), 0.35, A, 0, 0, 1));
    for (const sx of [-1, 1]) {
      const cap = [[cx + sx * hw - 7, spring], [cx + sx * hw + 7, spring], [cx + sx * hw + 5, spring + 5], [cx + sx * hw - 5, spring + 5]];
      out.push(ink ? polyLine(cap, 0.5, "ink", 1, true) : fillPoly(cap, "accent"));
    }
  });
  [[230, 0], [205, 8], [180, 16]].forEach(([hw, dy]) => out.push(seg([[cx - hw, base + 8 - dy], [cx + hw, base + 8 - dy]], 0.6, A)));
  // drifting motes in the light
  const motes = Array.from({ length: 70 }, () => { const a = deg(60 + r() * 60), d = 260 + r() * 700; return polar(ox, oy, d, a); })
    .filter(([x, y]) => x > CLIP_IN && x < W - CLIP_IN && y > CLIP_IN && y < H - CLIP_IN);
  out.push(...motes.map(([x, y], i) => disc(x, y, 0.5 + (i % 3) * 0.3, A)));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage.
const texture = () => () => ({ w: 44, h: 44, items: [
  line([[4, 8], [10, 7], [15, 8.5]], 0.3, "light", 0, 0, 0.35), line([[24, 30], [30, 29], [35, 30.8]], 0.3, "light", 0, 0, 0.35), disc(34, 12, 0.4, "accent", 0.08),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
