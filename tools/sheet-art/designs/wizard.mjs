// Wizard: star charts and arcane geometry. Astrolabe roundels at the corners, a star-tick frame channel,
// an ecliptic strip across the header, an eight-point star crossed by an orbit as the sigil, and a
// celestial sphere with meridians, constellations and a graduated compass star behind the sheet.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, TAU, arcLine, blob, dashArc, deg, disc, dotArc, dots, edgeSlots, ellipseLine, ellipsePts,
  fillPoly, hatch, line, midSides, place, polar, polyLine, ringLine, rng, scatter, seg, sideRuns, star, starPts, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "wizard", name: "Wizard", accent: "#34508A", wash: "#2F5E73", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Wizard"] },
  motif: "Star charts, orbit arcs, astrolabe roundels, star-tick border",
};

/** half-facets of an n-point star: alternate halves solid, the rest left to the outline (ink richness) */
export const facets = (cx, cy, R, r, n, rot, tone = "ink", alpha = 1) => Array.from({ length: n }, (_, i) => {
  const a = rot + (i * TAU) / n;
  return fillPoly([[cx, cy], polar(cx, cy, R, a), polar(cx, cy, r, a + Math.PI / n)], tone, alpha);
});
/** crescent with its belly towards +x, rotated by rot */
const crescent = (cx, cy, r, rot, tone = "ink") => {
  const outer = Array.from({ length: 14 }, (_, i) => polar(0, 0, r, deg(-75 + (150 * i) / 13)));
  const inner = Array.from({ length: 12 }, (_, i) => polar(-0.5 * r, 0, 0.86 * r, deg(62 - (124 * i) / 11)));
  return place([fillPoly([...outer, ...inner], tone)], cx, cy, rot)[0];
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 11 + i, 0.3)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.4, "ink", 21 + i, 0.25)));
  if (ink) { // astrolabe limb: degree ticks inside the inner line, a hairline outside the outer one
    sideRuns(W, H, FRAME_OUT - 2.2, 40).forEach((r) => out.push(seg(r, 0.3, "ink")));
    const ticks = [];
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN, 46)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, n = Math.round(len / 6), inward = (horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? 1 : -1));
      for (let k = 0; k <= n; k++) {
        const t = (len * k) / n, l = k % 5 === 0 ? 2.6 : 1.3;
        ticks.push(horiz ? [[x0 + t, y0], [x0 + t, y0 + inward * l]] : [[x0, y0 + t], [x0 + inward * l, y0 + t]]);
      }
    }
    out.push(strokes(ticks, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) // orbit node: a small planet riding the channel
    out.push(...place([disc(0, 0, 3.8, "paper"), ringLine(0, 0, 3.8, 0.5), disc(0, 0, 1.5, "accent"),
      ...(ink ? [ringLine(0, 0, 5.6, 0.3), dots([[0, -5.6], [0, 5.6]], 0.6, "ink")] : [])], x, y, a));
  return out;
};

const corner = (ink) => () => toCorner([
  seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.0), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.4),
  seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.0), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.4),
  dotArc(24, 24, 20, deg(12), deg(78), 11, 0.45, "ink"),
  ...(ink ? [dotArc(24, 24, 23, deg(20), deg(70), 9, 0.35, "ink")] : []),
  arcLine(24, 24, 16.5, deg(18), deg(72), 0.35, ink ? "ink" : "accent"),
  disc(35.67, 35.67, 2.3, "paper"), ringLine(35.67, 35.67, 2.3, 0.35), disc(35.67, 35.67, 1.2, "accent"),
  disc(24, 24, 11.2, "paper"), ringLine(24, 24, 10.7, 0.9), ringLine(24, 24, 8.3, 0.45, ink ? "ink" : "accent"),
  ...(ink ? [tickRing(24, 24, 8.8, 10, 24, 0.3)] : []),
  star(24, 24, 7, 1.6, "accent"),
  ...(ink ? facets(24, 24, 7, 1.6, 4, -Math.PI / 2, "paper") : []),
  ...(ink ? [polyLine(starPts(24, 24, 7, 1.6), 0.3, "ink", 1, true)] : []),
  star(24, 24, 4.6, 1.2, "ink", 4, -Math.PI / 4), disc(24, 24, 1.3, "paper"), disc(24, 24, 0.6, "accent"),
]);

const band = (ink) => () => {
  const y = (x) => 10 + 3.5 * Math.sin(x / 85 + 0.6);
  const xs = Array.from({ length: 45 }, (_, i) => 64 + (484 * i) / 44), curve = xs.map((x) => [x, y(x)]);
  const ticks = Array.from({ length: 49 }, (_, i) => { const x = 66 + i * 10; return [[x, y(x) + 0.8], [x, y(x) + (i % 5 ? 2.3 : 4)]]; });
  const r = rng(707), stars = [0.06, 0.15, 0.22, 0.34, 0.41, 0.58, 0.66, 0.79, 0.88, 0.95].map((t) => { const x = 64 + 484 * t; return [x, y(x) + (r() - 0.5) * 7]; });
  const cx = 300, cy = 24, rot = deg(-10);
  return [
    line(curve, 0.45, "accent", 0, 0, 0.42), ...(ink ? [line(curve.map(([x, v]) => [x, v - 2.2]), 0.3, "ink", 0, 0, 0.35)] : []),
    strokes(ticks, 0.3, "ink", 0.3),
    ...stars.map(([x, v], k) => (k % 3 === 0 ? star(x, v, 2.6, 0.7, "accent", 4, -Math.PI / 2, 0.6) : disc(x, v, 0.6 + (k % 2) * 0.5, "accent", 0.55))),
    ...[[11, 3.4], [19, 5.8], [27, 8.4]].map(([rx, ry]) => ellipseLine(cx, cy, rx, ry, rot, 0.35, "ink", 0.28)),
    disc(cx, cy, 1.9, "accent", 0.3), disc(...ellipsePts(cx, cy, 27, 8.4, rot, 9)[6], 1, "accent", 0.3),
    ...(ink ? [strokes([[stars[1], stars[2]], [stars[2], stars[3]], [stars[6], stars[7]]], 0.3, "mid", 0.5)] : []),
  ];
};

const sigil = (ink) => () => {
  const rot = deg(-28), planet = ellipsePts(50, 50, 43, 12.5, rot, 40)[27];
  return [
    ...(ink ? [dotArc(50, 50, 48, 0, TAU * (47 / 48), 48, 0.55, "ink")] : []),
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), tickRing(50, 50, 41.6, 43.4, 32, 0.9, "ink", 1, 0, 4, 44.4),
    star(50, 50, 22, 5.5, "ink", 4, -Math.PI / 4),
    star(50, 50, 32, 7.5, "accent"),
    ...(ink ? [...facets(50, 50, 32, 7.5, 4, -Math.PI / 2, "paper"), polyLine(starPts(50, 50, 32, 7.5), 1, "ink", 1, true)] : []),
    ellipseLine(50, 50, 43, 12.5, rot, 3.4, "paper"), ellipseLine(50, 50, 43, 12.5, rot, 1.3, "ink"),
    disc(...planet, 5.4, "paper"), disc(...planet, 4.2, "accent"), ringLine(...planet, 4.2, 0.9),
    disc(50, 50, 5.6, "paper"), ringLine(50, 50, 5.6, 1.1), disc(50, 50, 2.4, "accent"),
    star(24, 26, 3.8, 1, "accent"), star(76, 74, 3.8, 1, "accent"), star(73, 22, 2.4, 0.9, "ink"),
  ];
};

const mark = (ink) => () => [ringLine(5, 5, 4.2, 0.55), ...(ink ? [ringLine(5, 5, 2.7, 0.47, "mid")] : []), star(5, 5, 3.5, 0.9, "accent")];

const ornament = (ink) => () => [
  seg([[3, 10], [9.5, 10]], 0.6), seg([[50.5, 10], [57, 10]], 0.6), disc(12, 10, 1.1, "accent"), disc(48, 10, 1.1, "accent"),
  crescent(19, 10, 3.3, 0), crescent(41, 10, 3.3, Math.PI),
  ...(ink ? [dotArc(30, 10, 9.6, deg(205), deg(335), 7, 0.4), dotArc(30, 10, 9.6, deg(25), deg(155), 7, 0.4)] : []),
  disc(30, 10, 7.3, "paper"), ringLine(30, 10, 7, 0.8), star(30, 10, 3.9, 1.1, "ink", 4, -Math.PI / 4), star(30, 10, 6.2, 1.4, "accent"),
  ...(ink ? facets(30, 10, 6.2, 1.4, 4, -Math.PI / 2, "paper") : []),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 34).map((s) => ({
  x: s.x, y: s.y,
  items: place(s.k % 2 === 0
    ? [star(0, 0, 2.3, 0.7, "accent"), ...(ink ? [ringLine(0, 0, 3.4, 0.3)] : [])]
    : [disc(0, 0, 0.8, "accent"), ...(ink ? [dots([[-2.2, 0], [2.2, 0]], 0.35, "ink")] : [])], s.x, s.y),
}));

const background = (ink) => (W, H) => {
  // Every background follows one rule: lines and marks are opaque (alpha 1) so crossings never darken, and only
  // the soft fills carry alpha (drawn first). The layer's maxOpacity then fixes the darkest tone (§9.9 limits).
  const r = rng(W * 7 + H), out = [], A = ink ? "ink" : "accent", Wt = ink ? "mid" : "wash";
  const cx = W * 0.78, cy = H * 0.27, sx = W * 0.25, sy = H * 0.76;
  const big = starPts(sx, sy, 98, 20), small = starPts(sx, sy, 62, 14, 4, -Math.PI / 4);
  // soft: a nebula drifting from the sphere to the compass, the sphere's core star, the compass star
  const spine = Array.from({ length: 24 }, (_, i) => { const t = i / 23; return [W * 0.98 - t * W * 0.9, H * 0.16 + t * H * 0.62 + Math.sin(t * 6.5) * 22]; });
  const wid = (t) => 26 + 52 * Math.sin(Math.PI * t) + 10 * Math.sin(t * 17);
  const nebula = [...spine.map(([x, y], i) => [x - wid(i / 23) * 0.45, y - wid(i / 23)]), ...spine.map(([x, y], i) => [x + wid(i / 23) * 0.45, y + wid(i / 23) * 0.8]).reverse()];
  if (ink) out.push(hatch(nebula, 62, 3, 0.5, "mid"), hatch(starPts(cx, cy, 34, 8), 45, 2.2, 0.5, "ink"), hatch(big, 30, 2.8, 0.5, "mid"), hatch(small, 120, 2.8, 0.5, "ink"));
  else out.push(blob(nebula, 77, "wash", 2, 0.55), disc(cx, cy, 46, "wash", 0.3), star(cx, cy, 34, 8, "accent", 4, -Math.PI / 2, 0.8), star(cx, cy, 22, 5, "wash", 4, -Math.PI / 4, 0.7),
    disc(sx, sy, 106, "wash", 0.22), fillPoly(big, "wash", 0.6), fillPoly(small, "accent", 0.75));
  // celestial sphere: rings, meridians, a graduated ecliptic
  for (let k = 1; k <= 7; k++) out.push(k % 3 === 0 ? dashArc(cx, cy, k * 46, 0, TAU, 4, 4, 0.5, A) : ringLine(cx, cy, k * 46, k % 2 ? 1.1 : 0.6, A));
  out.push(strokes(Array.from({ length: 24 }, (_, i) => [polar(cx, cy, 46, (i * TAU) / 24), polar(cx, cy, 322, (i * TAU) / 24)]), 0.4, A));
  const rot = deg(-24), e1 = ellipsePts(cx, cy, 300, 104, rot, 73), e2 = ellipsePts(cx, cy, 316, 117, rot, 73);
  out.push(ellipseLine(cx, cy, 300, 104, rot, 0.6, A), ellipseLine(cx, cy, 316, 117, rot, 0.6, A), strokes(e1.slice(0, -1).map((p, i) => [p, e2[i]]), 0.3, A),
    polyLine(starPts(cx, cy, 34, 8), 0.5, A, 1, true));
  // graduated compass star, lower left
  out.push(ringLine(sx, sy, 118, 0.9, A), ringLine(sx, sy, 106, 0.4, A), tickRing(sx, sy, 106, 111, 72, 0.3, A, 1, 0, 6, 117),
    polyLine(big, 0.6, A, 1, true), polyLine(small, 0.4, A, 1, true), ringLine(sx, sy, 10, 0.6, A), disc(sx, sy, 3, A));
  // constellations and a star field
  const clusters = [[0.16, 0.18], [0.42, 0.42], [0.66, 0.58], [0.84, 0.8], [0.12, 0.47], [0.52, 0.86]];
  for (const [fx, fy] of clusters) {
    const n = 4 + Math.floor(r() * 4), pts = scatter(r, n, W * fx - 60, H * fy - 45, W * fx + 60, H * fy + 45);
    out.push(polyLine(pts, 0.6, A));
    pts.forEach((p, k) => out.push(k === 0 ? star(...p, 3.6, 0.9, A) : disc(...p, 1 + r() * 1.1, A)));
  }
  const field = scatter(r, 260, CLIP_IN, CLIP_IN, W - CLIP_IN, H - CLIP_IN);
  out.push(dots(field.filter((_, k) => k % 3 === 0), 1.0, A), dots(field.filter((_, k) => k % 3 === 1), 0.65, Wt), dots(field.filter((_, k) => k % 3 === 2), 0.4, A));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage.
const texture = () => () => ({ w: 40, h: 40, items: [disc(6, 9, 0.6, "accent", 0.07), disc(27, 24, 0.45, "ink", 0.05), disc(17, 35, 0.4, "wash", 0.06)] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
