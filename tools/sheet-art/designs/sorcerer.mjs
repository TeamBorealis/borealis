// Sorcerer: inner fire. A double rule with spiral curls mid-side, coiled-flame corners, a running flame scroll over the
// header, a spiral spark (a tapered coil breaking into a flame tongue) as the sigil, and rising flame tongues, large
// swirls and drifting embers behind the sheet. Curves and tapered strokes only: no stars, no orbits.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, arcLine, deg, disc, dotArc, dots, edgeSlots, hatch, line, midSides, place, polar,
  polyLine, ringLine, rng, seg, sideRuns, spline, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "sorcerer", name: "Sorcerer", accent: "#8E2F4F", wash: "#9A4A2C", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Sorcerer"] },
  motif: "Coiling flame lines, spiral curls, sparks and embers",
};

/** spiral centreline from radius r0 (inner) to r1 (outer) over `turns`, starting at angle a0 (clockwise on screen) */
export const spiralPts = (cx, cy, r0, r1, turns, a0 = 0, n = 48) =>
  Array.from({ length: n }, (_, i) => { const t = i / (n - 1); return polar(cx, cy, r0 + (r1 - r0) * t, a0 + t * turns * TAU); });
/** closed outline of a ribbon along a centreline, half-width hw(t) for t in 0..1 */
export const ribbonPts = (c, hw) => {
  const L = [], R = [];
  c.forEach((p, i) => {
    const q = c[Math.min(c.length - 1, i + 1)], o = c[Math.max(0, i - 1)], dx = q[0] - o[0], dy = q[1] - o[1], l = Math.hypot(dx, dy) || 1, h = hw(i / (c.length - 1));
    L.push([p[0] - (dy / l) * h, p[1] + (dx / l) * h]); R.push([p[0] + (dy / l) * h, p[1] - (dx / l) * h]);
  });
  return [...L, ...R.reverse()];
};
/** smooth filled / stroked closed shape through points */
const shape = (pts, tone, alpha = 1) => ({ ops: spline(pts, true), fill: tone, alpha });
const outline = (pts, w, tone = "ink", alpha = 1) => ({ ops: spline(pts, true), stroke: tone, w, alpha });
/** quadratic-ish curve through three points, sampled */
const curve = (a, b, c, n = 16) => Array.from({ length: n }, (_, i) => { const t = i / (n - 1), u = 1 - t; return [u * u * a[0] + 2 * u * t * b[0] + t * t * c[0], u * u * a[1] + 2 * u * t * b[1] + t * t * c[1]]; });
/** a flame lick: tapered ribbon from a base point bending to a tip, widest near the base */
const lick = (a, b, c, w) => ribbonPts(curve(a, b, c, 18), (t) => w * Math.pow(1 - t, 0.85) * Math.min(1, 0.35 + t * 4));
/** small teardrop flame centred at the origin, tip towards -y */
const drop = (s) => [...Array.from({ length: 11 }, (_, i) => polar(0, s * 0.9, s, deg(-20 + (220 * i) / 10))), [0, -s * 1.9]];
/** a coil: spiral ribbon thin at the centre, thickening outwards, then tapering into a rising tongue */
const coil = (cx, cy, r1, turns, a0, hw, tail) => {
  const sp = spiralPts(cx, cy, r1 * 0.12, r1, turns, a0, 40), end = sp[sp.length - 1], prev = sp[sp.length - 2];
  const dx = end[0] - prev[0], dy = end[1] - prev[1], l = Math.hypot(dx, dy);
  const t1 = [end[0] + (dx / l) * tail * 0.5, end[1] + (dy / l) * tail * 0.5], tip = [t1[0] + tail * 0.25, t1[1] - tail * 0.75];
  const c = [...sp, ...curve(end, t1, tip, 12).slice(1)], n = c.length, k = sp.length / n;
  return ribbonPts(c, (t) => (t < k ? hw * (0.18 + 0.82 * Math.pow(t / k, 0.7)) : hw * Math.pow(1 - (t - k) / (1 - k), 0.9)));
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 91 + i, 0.25)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.4, "ink", 101 + i, 0.2)));
  if (ink) { // a heat ripple: a fine wave just inside the inner line
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN, 46)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, inward = horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? 1 : -1);
      for (const [s, e] of [[0, len / 2 - 14], [len / 2 + 14, len]]) {
        const n = Math.max(2, Math.round((e - s) / 2)), pts = Array.from({ length: n + 1 }, (_, i) => {
          const t = s + ((e - s) * i) / n, o = inward * (2.2 + 0.9 * Math.sin(t / 3.2));
          return horiz ? [x0 + t, y0 + o] : [x0 + o, y0 + t];
        });
        out.push(polyLine(pts, 0.3, "ink"));
      }
    }
  }
  for (const [x, y, a] of midSides(W, H)) { // spiral curl with two sparks
    const c = coil(0, 0.6, 3.6, 1.3, deg(200), 0.95, 0);
    out.push(...place([disc(0, 0, 4.6, "paper"), shape(c, ink ? "ink" : "accent"), ...(ink ? [ringLine(0, 0.6, 4.6, 0.3)] : []),
      disc(-6.6, 0, 0.75, "accent"), disc(6.6, 0, 0.75, "accent")], x, y, a));
  }
  return out;
};

const corner = (ink) => () => {
  const main = coil(24, 24, 8.6, 1.6, deg(150), 1.9, 0);
  const l1 = lick([29.5, 27], [34, 27.5], [38.6, 31.5], 1.5), l2 = lick([27, 29.5], [27.5, 34], [31.5, 38.6], 1.5), l3 = lick([30.6, 30.6], [35, 34], [36.4, 38.4], 1.1);
  const fill = ink ? "paper" : "accent";
  return toCorner([
    seg([[31, FRAME_OUT], [40.5, FRAME_OUT]], 1.0), seg([[31, FRAME_IN], [40.5, FRAME_IN]], 0.4),
    seg([[FRAME_OUT, 31], [FRAME_OUT, 40.5]], 1.0), seg([[FRAME_IN, 31], [FRAME_IN, 40.5]], 0.4),
    disc(24, 24, 11.4, "paper"),
    shape(l1, fill), shape(l2, fill), shape(l3, ink ? "ink" : "wash"),
    ...(ink ? [outline(l1, 0.3), outline(l2, 0.3)] : []),
    ringLine(24, 24, 11, 0.9), ...(ink ? [dotArc(24, 24, 13.4, deg(-35), deg(125), 12, 0.3)] : [arcLine(24, 24, 13.2, deg(-30), deg(120), 0.35, "accent")]),
    shape(main, ink ? "ink" : "accent"), disc(24, 24, 0.9, ink ? "paper" : "ink"),
    dots([[38.6, 26.4], [26.4, 38.6]], 0.6, "accent"),
  ]);
};

const band = (ink) => () => {
  const out = [], cx = 306, y0 = 9, per = 36;
  for (const [a, b] of [[64, cx - 22], [cx + 22, 548]]) {
    const n = Math.round((b - a) / 1.5), wave = Array.from({ length: n + 1 }, (_, i) => { const x = a + ((b - a) * i) / n; return [x, y0 + 2.2 * Math.sin(((x - 64) / per) * TAU)]; });
    out.push(polyLine(wave, 0.45, "accent", 0.42));
    if (ink) out.push(polyLine(wave.map(([x, y]) => [x, y + 2]), 0.3, "mid", 0.35));
    const curls = [];
    for (let x = 64 + per * 0.25; x < b - 4; x += per) if (x > a + 4) {
      curls.push(spiralPts(x + 2.6, y0 - 4.6, 0.6, 2.6, -0.85, deg(90), 12));
      out.push(disc(x + per / 2, y0 + 5.2, 0.6, "accent", 0.45));
    }
    curls.forEach((c) => out.push(line(c, 0.4, "ink", 0, 0, 0.35)));
  }
  const c = coil(cx, y0 + 1, 7, 1.5, deg(160), 1.6, 0);
  out.push(ringLine(cx, y0 + 1, 9.6, 0.4, "ink", 0.35), { ...shape(c, "accent"), alpha: 0.42 });
  if (ink) out.push(dotArc(cx, y0 + 1, 12, deg(15), deg(165), 10, 0.35, "ink", 0.35));
  return out;
};

const sigil = (ink) => () => {
  const main = coil(50, 55, 27, 1.75, deg(170), 5.4, 30);
  const inner = spiralPts(50, 55, 3, 17, 1.2, deg(350), 30);
  const t1 = lick([24, 66], [17, 54], [24, 40], 2.6), t2 = lick([67, 77], [77, 70], [79, 58], 2.2);
  return [
    ...(ink ? [dotArc(50, 50, 48, 0, TAU * (47 / 48), 48, 0.55, "ink")] : []),
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9),
    ...(ink ? [tickRing(50, 50, 41.6, 43.6, 40, 0.9)] : []),
    shape(t1, ink ? "paper" : "wash"), outline(t1, 0.9), shape(t2, ink ? "paper" : "wash"), outline(t2, 0.9),
    ...(ink ? [hatch(t1, 90, 1.9, 0.9, "ink"), hatch(t2, 90, 1.9, 0.9, "ink")] : []),
    shape(main, ink ? "paper" : "accent"), ...(ink ? [hatch(main, 45, 2, 0.9, "ink")] : []), outline(main, 1.1),
    line(inner, 1.2, "ink"), disc(50, 55, 3.2, "paper"), ringLine(50, 55, 3.2, 1), disc(50, 55, 1.3, "accent"),
    dots([[70, 33], [33, 77]], 1.6, "accent"), dots([[77, 40], [26, 31]], 1.1, "ink"),
  ];
};

const mark = (ink) => () => [
  ringLine(5, 5, 4.2, 0.55), ...(ink ? [dotArc(5, 5, 3.3, deg(200), deg(330), 4, 0.3, "mid")] : []),
  { ...line(spiralPts(5, 5.2, 0.5, 2.7, 1.4, deg(160), 16), 0.7, "accent"), stroke: ink ? "ink" : "accent" }, disc(5, 5.2, 0.5, ink ? "ink" : "accent"),
];

const ornament = (ink) => () => {
  const c = coil(30, 10.6, 5.4, 1.5, deg(160), 1.3, 0);
  const lickL = lick([22.6, 10.6], [17, 13.5], [12.5, 7.2], 1.3), lickR = lick([37.4, 10.6], [43, 13.5], [47.5, 7.2], 1.3);
  return [
    seg([[3, 10], [9, 10]], 0.6), seg([[51, 10], [57, 10]], 0.6),
    shape(lickL, ink ? "paper" : "accent"), shape(lickR, ink ? "paper" : "accent"), ...(ink ? [outline(lickL, 0.5), outline(lickR, 0.5)] : []),
    disc(10.6, 12.6, 0.9, "accent"), disc(49.4, 12.6, 0.9, "accent"),
    disc(30, 10, 7.4, "paper"), ringLine(30, 10, 7.2, 0.8), ...(ink ? [dotArc(30, 10, 9.4, deg(200), deg(340), 7, 0.4)] : []),
    shape(c, ink ? "ink" : "accent"), disc(30, 10.6, 0.7, ink ? "paper" : "ink"),
  ];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 30).map((s) => ({
  x: s.x, y: s.y,
  items: place(s.k % 2 === 0
    ? (ink ? [{ ops: spline(drop(1.1).map(([x, y]) => [x, y + 0.5]), true), stroke: "ink", w: 0.3, alpha: 1 }, disc(0, 1.4, 0.4, "ink")] : [shape(drop(1.1).map(([x, y]) => [x, y + 0.5]), "accent")])
    : [disc(0, 0, 0.55, "accent"), ...(ink ? [dots([[-1.8, 0.6], [1.8, -0.6]], 0.3, "ink")] : [])], s.x, s.y, SIDE_ANGLE[s.side] + Math.PI),
}));

/** a rising flame tongue: from a base below the page up to a curled tip */
const tongue = (bx, base, tipY, sway, hw0, curl, phase) => {
  const n = 40, c = Array.from({ length: n }, (_, i) => {
    const t = i / (n - 1), y = base + (tipY - base) * t;
    return [bx + sway * Math.sin(phase + t * 3.4) * t + curl * Math.pow(t, 3), y];
  });
  const end = c[n - 1], hook = spiralPts(end[0] + Math.sign(curl || 1) * -9, end[1] + 4, 9, 2, -0.45 * Math.sign(curl || 1), Math.sign(curl || 1) > 0 ? 0 : Math.PI, 10).reverse();
  const cl = [...c, ...hook.slice(0, 6)];
  return ribbonPts(cl, (t) => hw0 * Math.pow(1 - t, 1.1) + 0.4);
};

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const r = rng(W * 5 + H * 3), out = [], A = ink ? "ink" : "accent", Wt = ink ? "mid" : "wash";
  const sx = W * 0.7, sy = H * 0.27;
  const specs = [[0.08, 0.42, 70, 46, 28], [0.3, 0.55, 90, 60, -30], [0.52, 0.4, 80, 54, 32], [0.74, 0.5, 100, 62, -26], [0.95, 0.38, 70, 48, -30],
    [0.19, 0.68, 60, 34, -20], [0.41, 0.72, 70, 40, 24], [0.63, 0.7, 60, 36, -22], [0.86, 0.66, 66, 40, 22]];
  const flames = specs.map(([fx, fy, hw, sway, curl], i) => ({ pts: tongue(W * fx, H + 60, H * fy, sway, hw, curl, i * 1.7), i }));
  // soft: a heat bloom behind the great swirl, then the flame tongues (back row first)
  if (ink) {
    out.push(hatch(Array.from({ length: 40 }, (_, i) => polar(sx, sy, 120, (i * TAU) / 40)), 60, 3.4, 0.4, "mid"));
    flames.forEach(({ pts, i }) => out.push(hatch(pts, i < 5 ? 80 : 100, i < 5 ? 3.4 : 2.6, 0.45, i < 5 ? "mid" : "ink")));
  } else {
    out.push(disc(sx, sy, 128, "wash", 0.3), disc(sx, sy, 70, "accent", 0.3));
    flames.forEach(({ pts, i }) => out.push(shape(pts, i < 5 ? "wash" : "accent", i < 5 ? 0.42 : 0.55)));
  }
  // flame outlines
  flames.forEach(({ pts, i }) => out.push(outline(pts, i < 5 ? 0.45 : 0.7, A)));
  // the great swirl: a double spiral with a spark heart
  out.push(line(spiralPts(sx, sy, 8, 150, 2.6, 0, 110), 1.1, A), line(spiralPts(sx, sy, 14, 132, 2.3, Math.PI, 100), 0.5, A), ringLine(sx, sy, 6, 0.8, A), disc(sx, sy, 2.6, A));
  // smaller swirls rising
  for (const [fx, fy, rr, turns, w] of [[0.2, 0.22, 46, 1.6, 0.7], [0.42, 0.12, 26, 1.4, 0.5], [0.33, 0.4, 34, 1.5, 0.6], [0.9, 0.52, 30, 1.4, 0.5], [0.55, 0.6, 22, 1.3, 0.45]])
    out.push(line(spiralPts(W * fx, H * fy, 3, rr, turns, r() * TAU, 50), w, A));
  // heat wisps above the tongues
  for (let k = 0; k < 9; k++) {
    const x = W * (0.06 + 0.11 * k) + r() * 20, y = H * (0.36 + r() * 0.3);
    out.push(line(Array.from({ length: 8 }, (_, i) => [x + 7 * Math.sin(i * 1.1 + k), y - i * 9]), 0.4, Wt));
  }
  // embers: denser towards the bottom
  const em = []; for (let t = 0; em.length < 230 && t < 4000; t++) { const p = [CLIP_IN + r() * (W - 2 * CLIP_IN), CLIP_IN + Math.sqrt(r()) * (H - 2 * CLIP_IN)]; em.push(p); }
  out.push(dots(em.filter((_, k) => k % 4 === 0), 1.2, A), dots(em.filter((_, k) => k % 4 === 1), 0.7, Wt), dots(em.filter((_, k) => k % 4 > 1), 0.45, A));
  out.push(strokes(em.filter((_, k) => k % 9 === 3).map(([x, y]) => [[x, y], [x + 1.4, y - 4]]), 0.4, A));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page): ember speckle.
const texture = () => () => ({ w: 42, h: 42, items: [
  disc(7, 9, 0.55, "accent", 0.07), disc(29, 20, 0.4, "wash", 0.07), disc(18, 36, 0.45, "ink", 0.05), seg([[36, 35], [36.6, 33.2]], 0.3, "accent", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
