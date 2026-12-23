// Gunslinger: the wild frontier. A twisted rope border with a stitched leather inner line and riveted conchos mid-side,
// tooled-leather corner guards, a wanted-poster double rule over the header, a revolver cylinder seen end-on over a
// six-point badge star as the sigil, bullet holes and cartridges along the frame, and desert mesas under a setting sun
// behind the sheet. Generic frontier shapes only, drawn from scratch.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, arcLine, deg, disc, dots, edgeSlots, fillPoly, hatch, line,
  midSides, place, polar, polyLine, ray, ringLine, rng, seg, sideRuns, starPts, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "gunslinger", name: "Gunslinger", accent: "#7B2D26", wash: "#A67C52", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Gunslinger"] },
  motif: "Twisted rope, rivets and tooled leather, wanted-poster rules, revolver cylinder, desert mesas at sunset",
};

// ---- geometry of the rope border (points from the paper edge)
const ROPE_A = 18.2; // outer edge of the rope
const ROPE_B = 21.8; // inner edge of the rope
const ROPE_PITCH = 2.7; // one twist
const STITCH = 28.4; // saddle stitching inside the inner line
const PLATE_GAP = 60; // frame runs stop here, under the corner guards
const EDGE_AT = 23.9; // edge details sit between the rope and the inner line

// ---- local helpers
/** map a run's local (u along the side, v from the paper edge) to page points for side s of a W x H page */
const sideMap = (W, H, side) => ({
  t: (u, v) => [u, v], b: (u, v) => [W - u, H - v], l: (u, v) => [v, H - u], r: (u, v) => [W - v, u],
})[side];
/** rope strands from u0 to u1 between v = ROPE_A and ROPE_B: one slanted, bowed stroke per twist */
const ropeOps = (map, u0, u1) => {
  const ops = [], h = ROPE_B - ROPE_A, n = Math.max(1, Math.round((u1 - u0) / ROPE_PITCH)), p = (u1 - u0) / n;
  for (let k = 0; k < n; k++) {
    const s = u0 + k * p;
    ops.push(["M", ...map(s, ROPE_A)], ["C", ...map(s + p * 0.95, ROPE_A + h * 0.08), ...map(s + p * 0.25, ROPE_B - h * 0.08), ...map(s + p * 1.2, ROPE_B)]);
  }
  return ops;
};
/** dashes along a straight run (saddle stitching) */
const dashRun = (map, u0, u1, v, dash, gap, skip = () => false) => {
  const pairs = [];
  for (let u = u0; u + dash <= u1; u += dash + gap) if (!skip(u, u + dash)) pairs.push([map(u, v), map(u + dash, v)]);
  return pairs;
};
/** dashes along a closed polygon */
const dashPoly = (pts, dash, gap) => {
  const pairs = [], n = pts.length;
  let carry = 0;
  for (let i = 0; i < n; i++) {
    const [x0, y0] = pts[i], [x1, y1] = pts[(i + 1) % n], len = Math.hypot(x1 - x0, y1 - y0);
    for (let t = carry; t < len; t += dash + gap) {
      const e = Math.min(len, t + dash);
      pairs.push([[x0 + ((x1 - x0) * t) / len, y0 + ((y1 - y0) * t) / len], [x0 + ((x1 - x0) * e) / len, y0 + ((y1 - y0) * e) / len]]);
      carry = t + dash + gap - len;
    }
  }
  return pairs;
};
/** rivet: a domed disc with an ink ring and a paper glint */
const rivet = (x, y, r, ink, ringW = 0.35, tone = "accent") => [disc(x, y, r, tone), ringLine(x, y, r, ringW), disc(x - r * 0.33, y - r * 0.33, r * 0.32, "paper", ink ? 1 : 0.85)];
/** scalloped concho outline: n lobes around (cx, cy) */
const conchoPts = (cx, cy, R, n, depth = 0.12, rot = 0) => Array.from({ length: n * 8 }, (_, i) => {
  const a = rot + (i * TAU) / (n * 8);
  return polar(cx, cy, R * (1 - depth * (1 - Math.abs(Math.cos((a - rot) * n / 2)))), a);
});
/** six-point badge star with ball tips */
const badge = (cx, cy, R, r, ball, ink, w, fine = w, rot = -Math.PI / 2) => {
  const pts = starPts(cx, cy, R, r, 6, rot), tips = pts.filter((_, i) => i % 2 === 0);
  return [
    ...(ink ? [fillPoly(pts, "paper"), hatch(pts, 45, Math.max(1.2, R * 0.075), fine, "ink")] : [fillPoly(pts, "accent")]),
    polyLine(pts, w, "ink", 1, true),
    ...tips.flatMap(([x, y]) => [disc(x, y, ball, ink ? "ink" : "accent"), ringLine(x, y, ball, Math.max(fine, w * 0.9))]),
  ];
};
/** revolver cylinder seen end-on: fluted rim, six chambers (five loaded), arbor in the middle */
const cylinder = (cx, cy, R, ink, w, fine = w, rot = -Math.PI / 2) => {
  const rim = Array.from({ length: 144 }, (_, i) => { const a = (i * TAU) / 144, f = Math.pow(Math.max(0, Math.cos(6 * (a - rot - Math.PI / 6))), 10); return polar(cx, cy, R * (1 - 0.13 * f), a); });
  const out = [fillPoly(rim, "paper"), ink ? hatch(rim, -45, Math.max(1, R * 0.09), fine, "mid") : fillPoly(rim, "mid", 0.22), polyLine(rim, w * 1.3, "ink", 1, true)];
  const d = R * 0.56, rc = R * 0.24;
  for (let k = 0; k < 6; k++) {
    const [x, y] = polar(cx, cy, d, rot + (k * TAU) / 6);
    if (k === 3) { out.push(disc(x, y, rc, "ink"), ringLine(x, y, rc, w)); continue; } // the empty chamber
    out.push(disc(x, y, rc, "paper"), ...(ink ? [] : [disc(x, y, rc, "wash", 0.85)]), ringLine(x, y, rc, w), ringLine(x, y, rc * 0.62, fine, ink ? "ink" : "mid"), disc(x, y, rc * 0.24, ink ? "ink" : "accent"));
  }
  out.push(disc(cx, cy, R * 0.15, "paper"), ringLine(cx, cy, R * 0.15, w), disc(cx, cy, R * 0.06, "ink"));
  return out;
};
/** a cartridge lying along +x from x0 (rim) to x0 + L (bullet tip), centred on y, half-height h */
const cartridge = (x0, y, L, h, ink, w, fine = w) => {
  const body = L * 0.62;
  const casePts = [[x0, y - h], [x0 + body, y - h], [x0 + body, y + h], [x0, y + h]];
  const tip = [[x0 + body, y - h * 0.86], ...Array.from({ length: 9 }, (_, i) => { const a = -Math.PI / 2 + (i * Math.PI) / 8; return [x0 + body + (L - body) * Math.max(0, Math.cos(a)) ** 0.8, y + h * 0.86 * Math.sin(a)]; }), [x0 + body, y + h * 0.86]];
  return [
    fillPoly(casePts, ink ? "paper" : "wash"), ...(ink ? [hatch(casePts, 0, Math.max(0.7, h * 0.55), fine, "mid")] : []), polyLine(casePts, w, "ink", 1, true),
    fillPoly(tip, ink ? "ink" : "accent"), polyLine(tip, w, "ink", 1, false),
    seg([[x0 - Math.sign(L) * w * 0.6, y - h * 1.18], [x0 - Math.sign(L) * w * 0.6, y + h * 1.18]], w * 1.4, "ink"), // rim
  ];
};

// ---- slots
const frame = (ink) => (W, H) => {
  const out = [];
  const runs = { t: W, b: W, l: H, r: H };
  for (const [side, L] of Object.entries(runs)) {
    const map = sideMap(W, H, side);
    if (!ink) out.push(fillPoly([map(PLATE_GAP, ROPE_A), map(L - PLATE_GAP, ROPE_A), map(L - PLATE_GAP, ROPE_B), map(PLATE_GAP, ROPE_B)], "wash", 0.32));
    out.push({ ops: ropeOps(map, PLATE_GAP, L - PLATE_GAP - ROPE_PITCH), stroke: "ink", w: 0.5, alpha: 1 });
    if (ink) out.push({ ops: ropeOps((u, v) => map(u + 0.7, v), PLATE_GAP, L - PLATE_GAP - ROPE_PITCH), stroke: "mid", w: 0.3, alpha: 1 }); // strand shading
    out.push(seg([map(PLATE_GAP, ROPE_A), map(L - PLATE_GAP, ROPE_A)], 0.3, "ink"), seg([map(PLATE_GAP, ROPE_B), map(L - PLATE_GAP, ROPE_B)], 0.3, "ink"));
    // saddle stitching inside the inner line, broken by the mid-side concho
    out.push(strokes(dashRun(map, PLATE_GAP + 2, L - PLATE_GAP - 2, STITCH, 2.1, 1.5, (a, b) => b > L / 2 - 9 && a < L / 2 + 9), 0.35, ink ? "ink" : "accent"));
  }
  sideRuns(W, H, FRAME_IN, PLATE_GAP).forEach((r, i) => out.push(line(r, 0.5, "ink", 911 + i, 0.2)));
  if (ink) sideRuns(W, H, FRAME_IN + 1.1, PLATE_GAP).forEach((r) => out.push(seg(r, 0.3, "mid"))); // tooled groove
  for (const [x, y, a] of midSides(W, H)) { // concho: scalloped leather rosette with a riveted centre, rope tied under it
    const c = conchoPts(0, 0, 6.4, 10, 0.14);
    out.push(...place([
      fillPoly(c, "paper"), ...(ink ? [hatch(c, 45, 1.1, 0.3, "mid")] : [fillPoly(c, "wash", 0.45)]), polyLine(c, 0.6, "ink", 1, true),
      ringLine(0, 0, 4.4, 0.35, ink ? "ink" : "accent"), ...(ink ? [disc(0, 0, 3.4, "paper"), tickRing(0, 0, 3.6, 4.2, 20, 0.3)] : []),
      ...rivet(0, 0, 2.2, ink, 0.4),
    ], x, y, a));
  }
  return out;
};

/** the corner guard: an L of tooled leather with tongue ends, chamfered outer corner (page points, top-left) */
const guardPts = (d = 0) => {
  const tongue = (x0, cy, half, len, n = 9) => Array.from({ length: n }, (_, i) => { const a = -Math.PI / 2 + (i * Math.PI) / (n - 1); return [x0 + len * Math.cos(a), cy + half * Math.sin(a)]; });
  const fillet = Array.from({ length: 7 }, (_, i) => polar(37, 37, 4 + d, -Math.PI / 2 - (i * Math.PI) / 12)); // inner corner, rounded
  const top = tongue(57, 23.5, 9.5 - d, 9 - d), left = top.map(([x, y]) => [y, x]).reverse(), c = 14 + d, k = 6 - d * 0.41;
  return [[c, c + k], [c + k, c], ...top, ...fillet, ...left];
};

const corner = (ink) => () => {
  const plate = guardPts(), inner = guardPts(2.1);
  const items = [
    fillPoly(plate, "paper"), ...(ink ? [hatch(plate, 45, 1.3, 0.3, "mid"), fillPoly(inner, "paper")] : [fillPoly(plate, "wash", 0.4)]), // ink: a hatched border band
    polyLine(plate, 1.0, "ink", 1, true), strokes(dashPoly(inner, 1.6, 1.2), 0.35, ink ? "ink" : "accent"),
  ];
  // tooling: a carved scroll along each arm, a leaf at every turn
  const wave = Array.from({ length: 25 }, (_, i) => { const x = 34 + i * 0.75; return [x, 23.5 + 3.2 * Math.sin((x - 34) * 0.42)]; });
  const leaves = [0, 1, 2].map((k) => { const x = 34 + (Math.PI / 2 + k * Math.PI) / 0.42, up = k % 2 ? 1 : -1, y = 23.5 - up * 3.2;
    return [[x, y], [x + 1.4, y - up * 1.6], [x + 3.4, y - up * 2.1], [x + 2.2, y - up * 0.4]]; });
  for (const flip of [false, true]) {
    const f = (pts) => (flip ? pts.map(([x, y]) => [y, x]) : pts);
    items.push(line(f(wave), 0.4, "ink"), ...leaves.map((l) => fillPoly(f(l), ink ? "ink" : "accent")), disc(...f([[33.6, 23.5]])[0], 0.8, ink ? "ink" : "accent"));
  }
  // concho rosette over the outer corner, rivets near the tongues
  const ros = conchoPts(23.5, 23.5, 7.6, 12, 0.12);
  items.push(fillPoly(ros, "paper"), ...(ink ? [hatch(ros, -45, 1.1, 0.3, "mid")] : []), polyLine(ros, 0.7, "ink", 1, true));
  items.push(...Array.from({ length: 8 }, (_, k) => { const a = (k * TAU) / 8 + TAU / 16; return fillPoly([polar(23.5, 23.5, 2.7, a - 0.3), polar(23.5, 23.5, 5.9, a), polar(23.5, 23.5, 2.7, a + 0.3)], ink ? "ink" : "accent"); }));
  items.push(...(ink ? [disc(23.5, 23.5, 3, "paper")] : []), ...rivet(23.5, 23.5, 2.2, ink, 0.4), ...rivet(56, 23.5, 1.7, ink), ...rivet(23.5, 56, 1.7, ink));
  return toCorner(items);
};

const band = (ink) => () => {
  const out = [], cx = 306, L = 64, R = 548, gap = 20;
  const both = (y, w, tone, a) => [seg([[L, y], [cx - gap, y]], w, tone, a), seg([[cx + gap, y], [R, y]], w, tone, a)];
  // wanted-poster rule: heavy rule, hairline, a row of small diamonds, a hairline
  out.push(...both(3.2, 1.3, "ink", 0.32), ...both(6, 0.35, "ink", 0.32), ...both(12.6, 0.35, "ink", 0.32));
  const dia = []; for (let x = L + 8; x <= R - 8; x += 9) if (Math.abs(x - cx) > gap + 4) dia.push([[x, 7.6], [x + 1.6, 9.3], [x, 11], [x - 1.6, 9.3]]);
  out.push(...dia.map((p) => fillPoly(p, ink ? "mid" : "accent", 0.4)));
  if (ink) out.push(...both(1.4, 0.3, "mid", 0.32));
  // nail heads at both ends: the poster is tacked up
  for (const x of [L - 5, R + 5]) out.push(disc(x, 7.6, 2.4, "paper"), ringLine(x, 7.6, 2.4, 0.4, "ink", 0.35), disc(x, 7.6, 1.1, "accent", 0.42));
  // centre: a small badge star in a ring
  out.push(disc(cx, 8, 7.4, "paper"), ringLine(cx, 8, 7.2, 0.4, "ink", 0.35), ...badge(cx, 8, 5.6, 2.9, 0.9, ink, 0.35, 0.3).map((it) => ({ ...it, alpha: 0.42 })));
  return out;
};

const sigil = (ink) => () => [
  ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.4, 60, 0.9)] : []),
  ...(ink ? [dots(Array.from({ length: 6 }, (_, k) => polar(50, 50, 30, -Math.PI / 2 + Math.PI / 6 + (k * TAU) / 6)), 1.3, "ink")] : []),
  ...badge(50, 50, 35, 19, 3.1, ink, 1.1, 0.9),
  ...cylinder(50, 50, 23, ink, 0.95, 0.9, -Math.PI / 2 + Math.PI / 6),
];

const mark = (ink) => () => {
  const pts = starPts(5, 5, 4.6, 2.5, 6);
  return [fillPoly(pts, ink ? "ink" : "accent"), polyLine(pts, 0.5, "ink", 1, true), disc(5, 5, 1.3, "paper"), ...(ink ? [ringLine(5, 5, 1.3, 0.47)] : [disc(5, 5, 0.55, "ink")])];
};

const ornament = (ink) => () => [
  seg([[2.5, 10], [5.5, 10]], 0.8), seg([[54.5, 10], [57.5, 10]], 0.8), disc(7.4, 10, 0.9, "accent"), disc(52.6, 10, 0.9, "accent"),
  ...cartridge(19.6, 10, -10.4, 2.1, ink, 0.55), // pointing left
  ...cartridge(40.4, 10, 10.4, 2.1, ink, 0.55),
  ...cylinder(30, 10, 8.4, ink, 0.55, 0.5, -Math.PI / 2 + Math.PI / 6),
];

const edges = (ink) => (W, H) => edgeSlots(W, H, 26, 70, 16).map((s) => {
  const crack = rng(Math.round(s.x * 7 + s.y * 13));
  const hole = () => [
    disc(0, 0, 1.55, "paper"), ringLine(0, 0, 1.25, 0.3, ink ? "ink" : "accent"), disc(0, 0, 0.85, "ink"),
    strokes(Array.from({ length: 4 }, (_, k) => { const a = (k * TAU) / 4 + crack() * 1.2; return [polar(0, 0, 1.45, a), polar(0, 0, 1.95, a + 0.15)]; }), 0.3, "ink"),
  ];
  const shell = () => cartridge(-2.6, 0, 5.2, 0.78, ink, 0.3);
  const [x, y] = { t: [s.x, EDGE_AT], b: [s.x, H - EDGE_AT], l: [EDGE_AT, s.y], r: [W - EDGE_AT, s.y] }[s.side];
  return { x, y, items: place(s.k % 2 === 0 ? hole() : shell(), x, y, SIDE_ANGLE[s.side]) };
});

/** a mesa range: flat tops, sheer cliffs, talus slopes to the ground. Returns the outline and the cliff faces */
const mesaRange = (r, x0, x1, ground, top, vary, scale, bottom) => {
  const pts = [[x0, bottom], [x0, ground]], faces = [];
  for (let x = x0; x < x1;) {
    x += (18 + r() * 60) * scale;
    if (x >= x1) break;
    const t = top + r() * vary, tal = (12 + r() * 14) * scale, tw = (40 + r() * 130) * scale, ledge = ground - (ground - t) * (0.28 + r() * 0.12);
    const a = [x + tal, ledge], b = [x + tal + 3 * scale, t], c = [x + tal + tw, t + r() * 3], d = [x + tal + tw + 4 * scale, ledge], e = [Math.min(x1, x + 2 * tal + tw + 6 * scale), ground];
    pts.push([x, ground], [x + tal * 0.55, ledge + (ground - ledge) * 0.35], a, b, [b[0] + tw * 0.35, t - 1.5 * scale], [b[0] + tw * 0.38, t], c, d, [d[0] + tal * 0.45, ledge + (ground - ledge) * 0.4], e);
    faces.push([a, b, c, d]);
    x = e[0];
  }
  pts.push([x1, ground], [x1, bottom]);
  return { pts, faces };
};
/** a saguaro cactus standing at (x, y), height h: trunk and two arms with rounded elbows and tops, one silhouette */
const saguaro = (x, y, h, flip = 1) => {
  const w = h * 0.11, t = w * 0.8, reach = h * 0.3, R = 2 * t + w * 0.7;
  /** an arm on side dir (+1 right) leaving the trunk at height `at`, rising by `up` (fractions of h), listed from its lower to its upper junction */
  const arm = (dir, at, up) => {
    const yb = y - h * at, cx = x + dir * reach, top = y - h * (at + up), C = [cx - dir * R, yb - R];
    const on = (c, r, th) => [c[0] + dir * r * Math.cos(th), c[1] + r * Math.sin(th)];
    const steps = (a0, a1, n) => Array.from({ length: n }, (_, i) => a0 + ((a1 - a0) * i) / (n - 1));
    return [[x + dir * w, yb], ...steps(Math.PI / 2, 0, 6).map((th) => on(C, R, th)), ...steps(0, -Math.PI, 9).map((th) => on([cx - dir * t, top], t, th)),
      ...steps(0, Math.PI / 2, 5).map((th) => on(C, R - 2 * t, th)), [x + dir * w, yb - 2 * t]];
  };
  const [lo, hi] = flip > 0 ? [[0.36, 0.34], [0.5, 0.28]] : [[0.5, 0.28], [0.36, 0.34]];
  const cap = Array.from({ length: 9 }, (_, i) => polar(x, y - h + w, w, Math.PI + (i * Math.PI) / 8));
  return [[x - w, y], ...arm(-1, ...lo), ...cap, ...arm(1, ...hi).reverse(), [x + w, y]];
};
/** the part of a polygon above y = yCut (Sutherland-Hodgman against one horizontal edge) */
const above = (pts, yCut) => {
  const out = [];
  for (let i = 0; i < pts.length; i++) {
    const p = pts[i], q = pts[(i + 1) % pts.length], pin = p[1] <= yCut, qin = q[1] <= yCut;
    if (pin) out.push(p);
    if (pin !== qin) out.push([p[0] + ((q[0] - p[0]) * (yCut - p[1])) / (q[1] - p[1]), yCut]);
  }
  return out;
};

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", Wt = ink ? "mid" : "wash", r = rng(W * 31 + H);
  const hy = H * 0.6, sx = W * 0.56, sR = W * 0.2, bottom = H + 20, P = (fx, fy) => [W * fx, H * fy];
  const half = (rad) => Array.from({ length: 49 }, (_, i) => polar(sx, hy, rad, Math.PI + (i * Math.PI) / 48));
  const sun = half(sR), halo = half(sR + 14);
  const rays = Array.from({ length: 11 }, (_, k) => ray(sx, hy, deg(193 + k * 15.4), sR + 22, sR + 480, deg(2), deg(4.4)));
  const far = mesaRange(r, CLIP_IN - 10, W - CLIP_IN + 10, hy + 16, hy - 60, 30, 0.85, bottom);
  // near layer: a broad mesa on the left, a butte with a lone spire on the right, open flats in between
  const near = [[-10, bottom], [-10, H * 0.49], P(0.215, 0.49), P(0.222, 0.497), P(0.25, 0.497), P(0.262, 0.6), P(0.3, 0.63), P(0.36, 0.71), P(0.44, 0.765), P(0.6, 0.775),
    P(0.68, 0.74), P(0.735, 0.7), P(0.745, 0.565), P(0.79, 0.56), P(0.795, 0.556), P(0.84, 0.558), P(0.85, 0.645), P(0.874, 0.65), P(0.882, 0.455), P(0.906, 0.452), P(0.914, 0.65),
    P(0.95, 0.69), [W + 10, H * 0.72], [W + 10, bottom]];
  const dunes = Array.from({ length: 25 }, (_, i) => { const x = -10 + ((W + 20) * i) / 24; return [x, H * 0.875 - 9 * Math.sin(i / 2.6 + 0.5) - 5 * Math.sin(i / 1.3)]; });
  const ground = [...dunes, [W + 10, bottom], [-10, bottom]];
  const cacti = [[0.15, 0.935, 96, 1], [0.83, 0.955, 118, -1], [0.5, 0.905, 52, 1]].map(([fx, fy, h, f]) => ({ x: W * fx, y: H * fy, h, pts: saguaro(W * fx, H * fy, h, f) }));
  // soft fills: rays, halo and sun, the far range, the near range, the dunes
  if (ink) {
    out.push(...rays.map((p, k) => hatch(p, 103 + k * 15.4, 3.6, 0.4, "mid")), hatch(sun, 0, 2.4, 0.45, "mid"));
  } else {
    out.push(...rays.map((p, k) => fillPoly(p, "wash", k % 2 ? 0.2 : 0.36)), fillPoly(halo, "wash", 0.32), fillPoly(sun, "accent", 0.45));
  }
  // heat bands knock out the lower sun (before anything stands in front of it)
  for (let k = 0; k < 5; k++) { const y0 = hy - sR * 0.6 + k * sR * 0.125, t = 1.4 + k * 1.25; out.push(fillPoly([[sx - sR - 16, y0], [sx + sR + 16, y0], [sx + sR + 16, y0 + t], [sx - sR - 16, y0 + t]], "paper")); }
  // each range stands in front of what lies behind it: a paper knockout, then its own tone
  out.push(fillPoly(far.pts, "paper"), ink ? hatch(far.pts, 70, 3.4, 0.4, "mid") : fillPoly(far.pts, "wash", 0.55));
  out.push(fillPoly(near, "paper"), ink ? hatch(near, -35, 2.6, 0.45, "ink") : fillPoly(near, "accent", 0.42));
  out.push(fillPoly(ground, "paper"), ink ? hatch(ground, 15, 3.8, 0.4, "mid") : fillPoly(ground, "wash", 0.45));
  out.push(arcLine(sx, hy, sR, Math.PI, TAU, 1.0, A), arcLine(sx, hy, sR + 14, deg(184), deg(356), 0.4, A));
  // the far range: outline and strata on its cliffs
  out.push(polyLine(far.pts, 0.5, A), ...far.faces.map((f) => hatch(f, 0, 6, 0.35, A)));
  // the near range: outline, banded strata above the flats, erosion runnels down the big mesa
  out.push(polyLine(near, 0.9, A), hatch(above(near, H * 0.69), 0, 8, 0.45, A));
  out.push(strokes(Array.from({ length: 14 }, () => { const x = W * (0.01 + r() * 0.24), y = H * (0.5 + r() * 0.05); return [[x, y], [x + 1.5, y + 16 + r() * 24]]; }), 0.4, A));
  // the flats: dune line, wheel ruts curving off to the horizon, stones
  out.push(line(dunes, 0.7, A, 931, 0.2));
  const rut = (dx) => Array.from({ length: 13 }, (_, i) => { const t = i / 12; return [W * 0.33 + dx * (1 - t) + 150 * t * t, H - CLIP_IN - t * (H * 0.215)]; });
  for (const dx of [-15, 15]) { const p = rut(dx), ds = []; for (let i = 0; i < p.length - 1; i++) ds.push([p[i], [(p[i][0] + p[i + 1][0] * 1.4) / 2.4, (p[i][1] + p[i + 1][1] * 1.4) / 2.4]]); out.push(strokes(ds, 0.9, A)); }
  out.push(dots(Array.from({ length: 46 }, () => [CLIP_IN + r() * (W - 2 * CLIP_IN), H * 0.9 + r() * (H * 0.1 - CLIP_IN)]), 0.8, A));
  // saguaros: silhouette, outline, a rib down the trunk
  for (const c of cacti) {
    out.push(ink ? fillPoly(c.pts, "paper") : fillPoly(c.pts, "accent", 0.62), ...(ink ? [hatch(c.pts, 90, 1.7, 0.4, "ink")] : []), polyLine(c.pts, 0.7, A, 1, true));
    if (!ink) out.push(seg([[c.x, c.y - 2], [c.x, c.y - c.h * 0.86]], 0.4, "paper"));
  }
  // sky: a few far birds and drifting dust
  for (const [fx, fy, k] of [[0.2, 0.16, 1], [0.27, 0.2, 0.8], [0.76, 0.12, 1.1], [0.69, 0.18, 0.7], [0.42, 0.09, 0.9]]) {
    const x = W * fx, y = H * fy;
    out.push(line([[x - 7 * k, y - 1.5 * k], [x - 3.5 * k, y - 3 * k], [x, y]], 0.7, A), line([[x, y], [x + 3.5 * k, y - 3 * k], [x + 7 * k, y - 1.5 * k]], 0.7, A));
  }
  const field = []; for (let t = 0; field.length < 90 && t < 2000; t++) { const p = [CLIP_IN + r() * (W - 2 * CLIP_IN), CLIP_IN + r() * (H * 0.44)]; if (Math.hypot(p[0] - sx, p[1] - hy) > sR + 30) field.push(p); }
  out.push(dots(field.filter((_, k) => k % 3 === 0), 0.8, A), dots(field.filter((_, k) => k % 3 !== 0), 0.5, Wt));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page): weathered parchment foxing and creases.
const texture = () => () => ({ w: 54, h: 46, items: [
  disc(9, 11, 0.6, "wash", 0.08), disc(11, 12.4, 0.35, "wash", 0.07), disc(40, 33, 0.45, "accent", 0.06),
  line([[22, 38], [27, 37.2], [32, 38.2]], 0.3, "mid", 0, 0, 0.06), seg([[44, 8], [49, 9.4]], 0.3, "wash", 0.07),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
