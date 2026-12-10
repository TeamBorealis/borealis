// Ranger: the trail. Compass ticks in the frame channel, pine sprays at the corners, a needle compass mid-side, a dashed
// trail over the header, a needle compass crossed by an arrow as the sigil, and a contour map with a trail and pines
// behind the sheet. Distinct from the Wizard (no star compasses or orbits): a needle and an arrow, not a star rose.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, deg, disc, dots, edgeSlots, fillPoly, hatch, line, midSides, mirrorDiag,
  pen, place, polar, polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "ranger", name: "Ranger", accent: "#3D5E3A", wash: "#6B4E35", maxOpacity: 0.24, inkMaxOpacity: 0.16,
  match: { classNames: ["Ranger"] },
  motif: "Pine needles, arrow fletching, compass ticks, contour maps",
};

/** compass needle: a long diamond split lengthwise, north half accent */
const needle = (cx, cy, L, w, a, ink, minW = 0.3) => {
  const n = polar(cx, cy, L, a), s = polar(cx, cy, L, a + Math.PI), l = polar(cx, cy, w, a - Math.PI / 2), r = polar(cx, cy, w, a + Math.PI / 2);
  return [fillPoly([n, r, [cx, cy], l], ink ? "ink" : "accent"), fillPoly([s, l, [cx, cy], r], "paper"), polyLine([n, r, s, l], Math.max(minW, w * 0.22), "ink", 1, true)];
};
/** pine spray: a twig with paired needles along it */
const spray = (pts, nLen, w, tone, every = 1.6) => {
  const out = [], pairs = [];
  for (let i = 1; i < pts.length; i++) {
    const [x0, y0] = pts[i - 1], [x1, y1] = pts[i], len = Math.hypot(x1 - x0, y1 - y0), a = Math.atan2(y1 - y0, x1 - x0);
    for (let t = 0; t < len; t += every) { const p = [x0 + ((x1 - x0) * t) / len, y0 + ((y1 - y0) * t) / len]; pairs.push([p, polar(...p, nLen, a + 0.6)], [p, polar(...p, nLen, a - 0.6)]); }
  }
  out.push(polyLine(pts, w * 1.6, "ink"), strokes(pairs, w, tone));
  return out;
};
/** arrow along angle a through (cx, cy), length L */
const arrow = (cx, cy, L, a, w, ink) => {
  const c = Math.cos(a), s = Math.sin(a), P = (u, v) => [cx + u * c - v * s, cy + u * s + v * c];
  return [seg([P(-L / 2, 0), P(L / 2 - 4, 0)], w), fillPoly([P(L / 2, 0), P(L / 2 - 7, -3.2), P(L / 2 - 5, 0), P(L / 2 - 7, 3.2)], "ink"),
    ...[0, 4].map((d) => fillPoly([P(-L / 2 + d, 0), P(-L / 2 + d + 4, -3.6), P(-L / 2 + d + 7, -3.6), P(-L / 2 + d + 3, 0), P(-L / 2 + d + 7, 3.6), P(-L / 2 + d + 4, 3.6)], ink ? "paper" : "accent")),
    ...(ink ? [0, 4].map((d) => polyLine([P(-L / 2 + d, 0), P(-L / 2 + d + 4, -3.6), P(-L / 2 + d + 7, -3.6), P(-L / 2 + d + 3, 0), P(-L / 2 + d + 7, 3.6), P(-L / 2 + d + 4, 3.6)], 0.9, "ink", 1, true)) : [])];
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 411 + i, 0.3)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.45, "ink", 421 + i, 0.25)));
  if (ink) { // compass ticks along the outer line, every 4 pt, long every 5th
    const t = [];
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_OUT, 44)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, n = Math.round(len / 4), d = horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? 1 : -1);
      for (let k = 0; k <= n; k++) { const s = (len * k) / n, l = k % 5 ? 1.4 : 2.6; t.push(horiz ? [[x0 + s, y0], [x0 + s, y0 + d * l]] : [[x0, y0 + s], [x0 + d * l, y0 + s]]); }
    }
    out.push(strokes(t, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) out.push(...place([disc(0, 0, 4.4, "paper"), ringLine(0, 0, 4, 0.45), ...needle(0, 0, 3.6, 1.2, -Math.PI / 2, ink)], x, y, a));
  return out;
};

const corner = (ink) => () => {
  const half = spray([[21, 21], [29, 24], [37, 26]], 3.4, 0.4, ink ? "ink" : "accent", 1.5);
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.0), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.45), seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.0), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.45),
    ...half, ...mirrorDiag(half),
    fillPoly(Array.from({ length: 16 }, (_, i) => polar(30.5, 30.5, i % 2 ? 2.6 : 3.4, (i * TAU) / 16 + deg(45))).map(([x, y]) => [30.5 + (x - 30.5) * 0.8, 30.5 + (y - 30.5) * 1.25]).map(([x, y]) => { const a = deg(45), dx = x - 30.5, dy = y - 30.5; return [30.5 + dx * Math.cos(a) - dy * Math.sin(a), 30.5 + dx * Math.sin(a) + dy * Math.cos(a)]; }), ink ? "ink" : "wash"),
    disc(21, 21, 4.6, "paper"), ringLine(21, 21, 4, 0.6), ...needle(21, 21, 3.4, 1.1, deg(-135), ink),
  ]);
};

const band = (ink) => () => {
  const y = (x) => 8 + 3 * Math.sin(x / 47 + 1);
  const dash = []; for (let x = 66; x < 546; x += 7) if (Math.abs(x - 306) > 16) dash.push([[x, y(x)], [x + 3.6, y(x + 3.6)]]);
  return [strokes(dash, 0.6, ink ? "ink" : "accent", 0.4),
    strokes(Array.from({ length: 49 }, (_, i) => { const x = 66 + i * 10; return [[x, 2.4], [x, i % 5 ? 3.8 : 5]]; }), 0.3, "ink", 0.3), seg([[64, 2.4], [548, 2.4]], 0.3, "ink", 0.3),
    disc(306, y(306), 5, "paper"), ringLine(306, y(306), 4.4, 0.4, "ink", 0.4), ...needle(306, y(306), 3.8, 1.2, deg(-60), ink).map((it) => ({ ...it, alpha: 0.45 })),
    ...[150, 462].map((x) => fillPoly([[x, y(x) - 4.5], [x + 3, y(x) + 0.5], [x - 3, y(x) + 0.5]], ink ? "mid" : "accent", 0.4))];
};

const sigil = (ink) => () => [
  ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []),
  ringLine(50, 50, 28, 1.4), tickRing(50, 50, 28.8, 32, 36, 0.9, "ink", 1, 0, 9, 36), ...(ink ? [tickRing(50, 50, 24.5, 27.2, 72, 0.9, "mid")] : []),
  ...arrow(50, 50, 70, deg(-38), 1.6, ink),
  ...needle(50, 50, 25, 5.6, -Math.PI / 2, ink), disc(50, 50, 3, "paper"), ringLine(50, 50, 3, 1),
];

const mark = (ink) => () => [ringLine(5, 5, 4.2, 0.5), ...needle(5, 5, 3.9, 1.5, deg(-45), ink, 0.47)];

const ornament = (ink) => () => [
  ...spray([[3, 10], [11, 10], [20, 10.4]], 2.6, 0.5, ink ? "ink" : "accent", 1.6), ...spray([[57, 10], [49, 10], [40, 10.4]], 2.6, 0.5, ink ? "ink" : "accent", 1.6),
  disc(30, 10, 6.4, "paper"), ringLine(30, 10, 5.8, 0.7), ...needle(30, 10, 5, 1.7, -Math.PI / 2, ink, 0.5),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 22).map((s) => ({
  x: s.x, y: s.y, items: place(s.k % 2 === 0 ? [seg([[0, -2.4], [0, 2.4]], 0.6), ...(ink ? [disc(0, 0, 0.7, "ink")] : [])] : [disc(0, 0, 0.75, "accent")], s.x, s.y, SIDE_ANGLE[s.side]),
}));

/** closed contour around (cx, cy): a wobbly ring whose wobble is shared by all levels of one hill */
const contour = (cx, cy, R, ph) => Array.from({ length: 48 }, (_, i) => { const a = (i * TAU) / 48; return polar(cx, cy, R * (1 + 0.18 * Math.sin(3 * a + ph) + 0.08 * Math.sin(5 * a + ph * 2)), a); });

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 23 + H);
  const hills = [[W * 0.7, H * 0.3, 230, 0.4], [W * 0.26, H * 0.7, 200, 2.2]];
  for (const [cx, cy, R, ph] of hills) for (let k = 0; k < 4; k++) { // soft stepped fill rising to the summit
    const c = contour(cx, cy, R * (1 - k * 0.22), ph);
    out.push(ink ? hatch(c, 30 + k * 40, 4 - k * 0.4, 0.45, "mid") : fillPoly(c, k % 2 ? "accent" : "wash", 0.2));
  }
  for (const [cx, cy, R, ph] of hills) for (let k = 0; k < 9; k++) out.push(line(contour(cx, cy, R * (1 - k * 0.1), ph), k % 3 === 0 ? 0.9 : 0.45, A, 0, 0, 1, true));
  // the trail: dashes winding between the hills, ending at a small camp mark
  const trail = Array.from({ length: 70 }, (_, i) => { const t = i / 69; return [CLIP_IN + 20 + t * (W - 2 * CLIP_IN - 40), H * 0.92 - t * H * 0.8 + 60 * Math.sin(t * 7)]; });
  const ds = []; for (let i = 0; i < trail.length - 1; i += 2) ds.push([trail[i], trail[i + 1]]);
  out.push(strokes(ds, 1.6, A), fillPoly([[trail[69][0] - 8, trail[69][1] + 6], [trail[69][0], trail[69][1] - 8], [trail[69][0] + 8, trail[69][1] + 6]], A));
  // pines scattered off the hills
  for (let i = 0; i < 14; i++) {
    const x = CLIP_IN + 20 + r() * (W - 2 * CLIP_IN - 40), y = CLIP_IN + 40 + r() * (H - 2 * CLIP_IN - 60), s = 10 + r() * 8;
    out.push(fillPoly([[x, y - 2.2 * s], [x + s * 0.7, y - s * 0.9], [x + s * 0.35, y - s * 0.9], [x + s, y], [x - s, y], [x - s * 0.35, y - s * 0.9], [x - s * 0.7, y - s * 0.9]], ink ? "paper" : "wash", ink ? 1 : 0.55));
    if (ink) out.push(polyLine([[x, y - 2.2 * s], [x + s * 0.7, y - s * 0.9], [x + s * 0.35, y - s * 0.9], [x + s, y], [x - s, y], [x - s * 0.35, y - s * 0.9], [x - s * 0.7, y - s * 0.9]], 0.5, "ink", 1, true));
    out.push(seg([[x, y], [x, y + s * 0.4]], 1.2, A));
  }
  // a big compass needle and ring in the lower right
  const cx = W * 0.78, cy = H * 0.78;
  out.push(ringLine(cx, cy, 70, 1.1, A), tickRing(cx, cy, 70, 78, 72, 0.45, A, 1, 0, 9, 84), ...needle(cx, cy, 64, 13, deg(-70), ink).map((it) => ({ ...it, ...(it.fill && it.fill !== "paper" ? { fill: A, alpha: 0.6 } : {}), ...(it.stroke ? { stroke: A } : {}) }))); // background stays in its own tones
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Bark grain.
const texture = () => () => ({ w: 44, h: 52, items: [
  line([[8, 6], [7, 14], [8.6, 22]], 0.3, "light", 0, 0, 0.3), line([[30, 26], [31.4, 34], [30, 42]], 0.3, "light", 0, 0, 0.3), disc(20, 40, 0.45, "wash", 0.07), disc(38, 10, 0.4, "accent", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});

