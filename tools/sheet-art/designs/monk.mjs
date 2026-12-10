// Monk: brush ink and stillness. A brush-stroke frame with bamboo-node edges, open brush circles at the corners and
// mid-sides, a bamboo stalk over the header, an open brush circle around a single dot as the sigil, and a great brush
// circle over misty mountain ranges with bamboo rising on the left behind the sheet. Generic shapes drawn from scratch.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, TAU, deg, disc, dotArc, dots, edgeSlots, fillPoly, hatch, line, midSides, pen, place,
  polar, polyLine, ringLine, rng, seg, sideRuns, spline, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "monk", name: "Monk", accent: "#2F6B66", wash: "#7E5B43", maxOpacity: 0.21, inkMaxOpacity: 0.16,
  match: { classNames: ["Monk"] },
  motif: "Brush-stroke circles, bamboo nodes, misty mountains",
};

// ---- local helpers
/**
 * Open brush circle: a pen sweep around (cx, cy) that starts heavy with a round cap and dries out to a pointed tail.
 * Angles in radians, sweep may be negative. Returns the filled outline and a sampler at(t) -> { a, rad, w }.
 */
const enso = (cx, cy, r, a0, sweep, wMax, seed, { wEnd = 0.16, wob = 0.03, n = 96 } = {}) => {
  const rr = rng(seed), p1 = rr() * TAU, p2 = rr() * TAU, p3 = rr() * TAU;
  const at = (t) => {
    const a = a0 + sweep * t;
    const rad = r * (1 + wob * Math.sin(2 * a + p1) + wob * 0.5 * Math.sin(5 * a + p2));
    const press = Math.min(1, 0.72 + (0.28 * t) / 0.07); // the brush lands, then presses in
    const dry = 1 - (1 - wEnd) * Math.pow(t, 1.25) + 0.04 * Math.sin(9 * t + p3); // and runs out of ink
    const tip = t > 0.94 ? Math.max(0.05, (1 - t) / 0.06) : 1;
    return { a, rad, w: wMax * press * dry * tip };
  };
  const S = Array.from({ length: n + 1 }, (_, i) => at(i / n));
  const outer = S.map(({ a, rad, w }) => polar(cx, cy, rad + w / 2, a)), inner = S.map(({ a, rad, w }) => polar(cx, cy, rad - w / 2, a)).reverse();
  const { a, rad, w } = S[0], u = [Math.cos(a), Math.sin(a)], d = [-Math.sin(a) * Math.sign(sweep), Math.cos(a) * Math.sign(sweep)];
  const p0 = polar(cx, cy, rad, a), cap = [1, 2, 3, 4, 5].map((k) => { const f = Math.PI - (k * Math.PI) / 6; return [p0[0] + (w / 2) * (u[0] * Math.cos(f) - d[0] * Math.sin(f)), p0[1] + (w / 2) * (u[1] * Math.cos(f) - d[1] * Math.sin(f))]; });
  return { pts: [...outer, ...inner, ...cap], at, cx, cy };
};
const ensoFill = (e, tone = "ink", alpha = 1) => ({ ops: spline(e.pts, true), fill: tone, alpha });
/** dry-brush streaks: paper hairlines running inside the stroke towards its tail */
const streaks = (e, specs, w) => specs.map(([f, t0, t1]) => {
  const pts = [];
  for (let k = 0; k <= 24; k++) { const t = t0 + ((t1 - t0) * k) / 24, s = e.at(t); if (s.w > w * 2.2) pts.push(polar(e.cx, e.cy, s.rad + f * s.w, s.a)); }
  return pts.length > 1 ? polyLine(pts, w, "paper") : null;
}).filter(Boolean);
/** points every `step` along a straight run, for brush strokes that need a hand wobble */
const along = ([[x0, y0], [x1, y1]], step) => { const n = Math.max(2, Math.round(Math.hypot(x1 - x0, y1 - y0) / step)); return Array.from({ length: n + 1 }, (_, i) => [x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * i) / n]); };
/** bamboo leaf: a lens-shaped brush stroke from base towards angle a, bending slightly */
const leaf = (x, y, a, len, w, seed, tone = "accent", alpha = 1, bend = 0.12) => {
  const tip = polar(x, y, len, a), mid = polar(x, y, len * 0.55, a + bend);
  return pen([[x, y], mid, tip], w, seed, tone, 1, 0, alpha);
};
/** a midrib for the ink leaves */
const rib = (x, y, a, len, w, bend = 0.12) => line([polar(x, y, len * 0.12, a), polar(x, y, len * 0.55, a + bend), polar(x, y, len * 0.85, a + bend * 0.6)], w, "paper");

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(pen(along(r, 24), 1.25, 71 + i, "ink", 0.3, 0.7)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.4, "ink", 81 + i, 0.25)));
  if (ink) { // a dry, broken second brush line inside the inner rule
    const r = rng(W * 13 + H), dash = [];
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN + 2.4, 44)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0;
      for (let t = 0; t < len;) {
        const l = Math.min(len - t, 10 + r() * 34), p = (s) => (horiz ? [x0 + s, y0] : [x0, y0 + s]);
        if (!(horiz ? Math.abs(x0 + t + l / 2 - W / 2) < 14 : Math.abs(y0 + t + l / 2 - H / 2) < 14)) dash.push([p(t), p(t + l)]);
        t += l + 2 + r() * 5;
      }
    }
    out.push(strokes(dash, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) { // small open brush circle, opening towards the sheet
    const e = enso(0, 0, 3.7, deg(115), deg(310), 1.5, 9, { wob: 0, wEnd: 0.3 });
    out.push(...place([disc(0, 0, 5.2, "paper"), ensoFill(e), disc(0, 0, 1.25, "accent"),
      ...(ink ? [dotArc(0, 0, 6.1, deg(-60), deg(240), 9, 0.4, "ink")] : [])], x, y, a));
  }
  return out;
};

const corner = (ink) => () => {
  const e = enso(23, 23, 8.8, deg(72), deg(312), 3.3, 5, { wob: 0.025 });
  const leaves = [[31, 32.5, deg(18), 11.5], [32.5, 31, deg(72), 11.5], [31.5, 31.5, deg(45), 8]];
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.15), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.4),
    seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.15), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.4),
    disc(23, 23, 10.9, "paper"),
    ensoFill(e), ...(ink ? streaks(e, [[0.2, 0.62, 0.97], [-0.18, 0.74, 0.97]], 0.3) : []),
    disc(23, 23, 2.5, "accent"), ...(ink ? [dotArc(23, 23, 4.9, 0, TAU * (13 / 14), 14, 0.3)] : []),
    ...leaves.map(([x, y, a, l], i) => leaf(x, y, a, l, i === 2 ? 2.1 : 2.6, 30 + i, ink && i === 2 ? "ink" : "accent")),
    ...(ink ? leaves.slice(0, 2).map(([x, y, a, l]) => rib(x, y, a, l, 0.3)) : []),
  ]);
};

const band = (ink) => () => {
  const out = [], cx = 306, nodes = [];
  for (let x = 64; x <= 548; x += 44) nodes.push(x);
  // stalk segments between nodes; the one under the brush circle is left out
  const runs = nodes.slice(0, -1).map((x, i) => [x, nodes[i + 1]]).filter(([a, b]) => !(a < cx && b > cx));
  runs.forEach(([a, b], i) => out.push(pen(along([[a + 1.6, 7.4], [b - 1.6, 7.4]], 12), 1.5, 91 + i, "ink", 0.35, 0.35, 0.3)));
  out.push(strokes(nodes.map((x) => [[x, 5.2], [x, 9.6]]), 0.35, "ink", 0.3));
  if (ink) out.push(line([[64, 10.4], [cx - 22, 10.4]], 0.3, "mid", 0, 0, 0.3), line([[cx + 22, 10.4], [548, 10.4]], 0.3, "mid", 0, 0, 0.3));
  // drooping leaf sprays at a few nodes
  [[152, 1], [240, -1], [416, 1], [504, -1]].forEach(([x, s], k) => [[deg(90 - s * 50), 13], [deg(90 - s * 22), 10], [deg(90 + s * 10), 8]].forEach(([a, l], j) =>
    out.push(leaf(x, 8.2, a, l, 2.3, 100 + k * 3 + j, ink ? "mid" : "accent", 0.3, s * 0.15))));
  const e = enso(cx, 13, 10.5, deg(-28), deg(316), 2.3, 17);
  out.push(ensoFill(e, ink ? "mid" : "accent", ink ? 0.26 : 0.32), disc(cx, 13, 2.1, ink ? "mid" : "accent", 0.3));
  if (ink) out.push(...streaks(e, [[0.2, 0.5, 0.97], [-0.15, 0.62, 0.97]], 0.3));
  return out;
};

const sigil = (ink) => () => {
  const e = enso(50, 50, 30, deg(-26), deg(318), 8.6, 3, { wob: 0.035, wEnd: 0.1 });
  const tail = e.at(0.995), drop = (k, f) => polar(50, 50, tail.rad + f, tail.a - deg(k));
  const dry = ink
    ? [[0.28, 0.42, 0.99], [0.1, 0.55, 0.99], [-0.08, 0.5, 0.97], [-0.26, 0.38, 0.95], [0.38, 0.7, 0.99], [-0.36, 0.78, 0.99]]
    : [[0.22, 0.6, 0.99], [-0.12, 0.72, 0.99], [0.05, 0.84, 0.99]];
  return [
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []), // the shared seal
    ensoFill(e), ...streaks(e, dry, 0.9),
    dots([drop(-9, 1.5), drop(-13.5, -2)], 1.05, "ink"),
    ...(ink ? [ringLine(50, 50.5, 10.4, 0.9), dotArc(50, 50.5, 13.6, 0, TAU * (23 / 24), 24, 0.5, "ink")] : []),
    disc(50, 50.5, 6.6, "accent"),
  ];
};

const mark = (ink) => () => {
  const e = enso(5, 5, 3.3, deg(-28), deg(316), 1.45, 4, { wob: 0, wEnd: 0.32 });
  return [ensoFill(e), disc(5, 5, ink ? 1.3 : 1.15, "accent"), ...(ink ? [ringLine(5, 5, 4.6, 0.47, "mid")] : [])];
};

const ornament = (ink) => () => {
  const e = enso(30, 10, 6, deg(-28), deg(316), 2.1, 8, { wob: 0.02, wEnd: 0.22 });
  return [
    pen(along([[2.6, 10.4], [20.5, 9.6]], 3), 1.7, 40, "ink", 0.95, 0.15), pen(along([[39.5, 9.6], [57.4, 10.4]], 3), 1.7, 41, "ink", 0.95, 0.15),
    ...(ink ? [seg([[6, 12.4], [17, 12.2]], 0.5, "mid"), seg([[43, 12.2], [54, 12.4]], 0.5, "mid")] : []),
    leaf(21.4, 9.2, deg(-150), 7, 1.9, 51, ink ? "ink" : "accent"), leaf(38.6, 9.2, deg(-30), 7, 1.9, 52, ink ? "ink" : "accent"),
    disc(30, 10, 8.4, "paper"), ensoFill(e), disc(30, 10, 1.7, "accent"),
    ...(ink ? [dotArc(30, 10, 9, deg(-20), deg(290), 13, 0.4, "ink")] : []),
  ];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 30).map((s) => ({
  x: s.x, y: s.y,
  items: place(s.k % 2 === 0
    ? [strokes([[[-0.65, -2.3], [-0.65, 2.3]], [[0.65, -2.3], [0.65, 2.3]]], 0.35, "ink"), ...(ink ? [dots([[0, -2.3], [0, 2.3]], 0.3, "ink")] : [])]
    : [disc(0, 0, 0.8, "accent"), ...(ink ? [ringLine(0, 0, 1.5, 0.3)] : [])], s.x, s.y, s.side === "l" || s.side === "r" ? Math.PI / 2 : 0),
}));

/** a mountain ridge across the page: the highest of a few peaks plus a small jagged noise */
const ridge = (W, base, peaks, seed) => {
  const r = rng(seed), ph = [r() * TAU, r() * TAU, r() * TAU];
  const pts = [];
  for (let x = CLIP_IN - 10; x <= W - CLIP_IN + 10; x += 7) {
    const h = Math.max(0, ...peaks.map(([px, ph0, pw]) => ph0 * Math.pow(Math.max(0, 1 - Math.abs(x - px) / pw), 1.25)));
    pts.push([x, base - h - 3 * Math.sin(x / 13 + ph[0]) - 2 * Math.sin(x / 5.3 + ph[1]) - 4 * Math.sin(x / 41 + ph[2])]);
  }
  return pts;
};

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule); mist is paper laid over the ranges
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 5 + H);
  const ex = W * 0.63, ey = H * 0.31, er = Math.min(W, H) * 0.3;
  // the dot: a soft sun inside the great brush circle
  out.push(ink ? hatch(Array.from({ length: 36 }, (_, i) => polar(ex, ey, er * 0.36, (i * TAU) / 36)), 0, 3, 0.5, "mid") : disc(ex, ey, er * 0.36, "wash", 0.55));
  if (ink) out.push(ringLine(ex, ey, er * 0.36, 0.6, "ink"));
  const e = enso(ex, ey, er, deg(-30), deg(318), 15, 23, { wob: 0.03, wEnd: 0.08, n: 160 });
  const dry = Array.from({ length: ink ? 9 : 6 }, (_, k) => [-0.36 + (0.72 * k) / (ink ? 8 : 5), 0.35 + r() * 0.35, 0.995]);
  out.push(ensoFill(e, A), ...streaks(e, dry, 0.6));
  // three mountain ranges, each with mist laid over its foot
  const ranges = [
    [H * 0.62, [[W * 0.18, 150, 190], [W * 0.46, 95, 150], [W * 0.8, 175, 210]], "wash", 0.32, 1.6],
    [H * 0.74, [[W * 0.06, 90, 140], [W * 0.34, 160, 180], [W * 0.66, 110, 160], [W * 0.98, 130, 170]], "accent", 0.42, 2.2],
    [H * 0.88, [[W * 0.22, 110, 170], [W * 0.58, 70, 150], [W * 0.86, 120, 170]], "wash", 0.62, 2.8],
  ];
  ranges.forEach(([base, peaks, tone, alpha, w], k) => {
    const top = ridge(W, base, peaks, 31 + k), body = [...top, [W, H], [0, H]];
    if (ink) out.push(hatch(body, [35, -35, 60][k], [3.4, 2.8, 2.2][k], 0.5, "mid"));
    else out.push(fillPoly(body, tone, alpha));
    out.push(pen(top, w, 41 + k, A, 0.5, 0.8));
    const m = rng(51 + k), my = base + 6, mist = [];
    for (let x = -10; x <= W + 10; x += 20) mist.push([x, my + 8 * Math.sin(x / 70 + m() * 2) + m() * 4]);
    const lower = mist.map(([x, y]) => [x, y + 30 + 10 * Math.sin(x / 55 + k)]).reverse();
    out.push(fillPoly([...mist, ...lower], "paper"));
    // drifting mist strokes along the band
    for (let j = 0; j < 4; j++) { const x0 = CLIP_IN + m() * (W - 260), y0 = my + 12 + m() * 14; out.push(pen(along([[x0, y0], [x0 + 90 + m() * 140, y0 - 3 + m() * 6]], 20), 1.1, 61 + k * 4 + j, A, 0.9, 1.2)); }
  });
  // bamboo rising on the left
  [[W * 0.085, H * 0.36, 9, 0.012], [W * 0.15, H * 0.47, 7, -0.018]].forEach(([x0, top, hw, lean], k) => {
    const x = (y) => x0 + (H - y) * lean, nodes = [];
    for (let y = H - 20; y > top; y -= 54 + k * 8) nodes.push(y);
    nodes.push(top);
    nodes.slice(0, -1).forEach((y, i) => {
      const y1 = nodes[i + 1] + 2.5, y0 = y - 2.5, q = [[x(y0) - hw, y0], [x(y1) - hw * 0.94, y1], [x(y1) + hw * 0.94, y1], [x(y0) + hw, y0]];
      out.push(ink ? hatch(q, 0, 2.6, 0.5, "mid") : fillPoly(q, "wash", 0.5));
      out.push(seg([q[0], q[1]], 0.8, A), seg([q[3], q[2]], 0.8, A));
    });
    out.push(...nodes.map((y, i) => pen([[x(y) - hw - 1.5, y + 0.6], [x(y), y - 0.4], [x(y) + hw + 1.5, y + 0.6]], 2.2, 70 + i + k * 20, A, 0.6, 0)));
    // leaf sprays at the upper nodes
    nodes.slice(-4).forEach((y, i) => {
      const s = (i + k) % 2 ? 1 : -1, bx = x(y) + s * hw;
      [[deg(90 - s * 70), 58], [deg(90 - s * 40), 66], [deg(90 - s * 15), 50]].forEach(([a, l], j) => {
        out.push(leaf(bx, y, a, l, 8, 200 + i * 5 + j + k * 40, A, 1, s * 0.12));
        if (ink) out.push(rib(bx, y, a, l, 0.5, s * 0.12));
      });
    });
  });
  // a few ink drops thrown off the brush
  out.push(dots(Array.from({ length: 9 }, () => polar(ex, ey, er + 14 + r() * 24, deg(-40 + r() * 34))), 1.3, A));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Rice paper fibres.
const texture = () => () => ({ w: 52, h: 52, items: [
  line([[5, 9], [10, 7.5], [16, 8.6]], 0.3, "light", 0, 0, 0.3), line([[30, 33], [33, 37], [38, 38.5]], 0.3, "light", 0, 0, 0.3),
  line([[41, 12], [46, 13.5]], 0.3, "light", 0, 0, 0.3), disc(20, 44, 0.45, "accent", 0.07), disc(47, 26, 0.4, "wash", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
