// Rogue: lockwork and night roofs. A thin double rule with keyhole escutcheons, meshed-gear corners, a pin-tumbler
// strip over the header, a key crossed with a narrow blade as the sigil, and rooftop silhouettes under a moon with
// large lock gears behind the sheet. Generic shapes only, fine line work throughout.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, TAU, dashArc, disc, dotArc, dots, edgeSlots, ellipsePts, fillPoly, hatch,
  line, midSides, place, polar, polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "rogue", name: "Rogue", accent: "#4B4458", wash: "#3D4F63", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Rogue"] },
  motif: "Lockwork, keyholes, pin tumblers, meshed gears, thin line work",
};

/** keyhole silhouette: round head of radius r centred at (cx, cy), slot widening downwards (+y) */
export const keyholePts = (cx, cy, r, n = 18) => {
  const a0 = Math.acos(0.42), span = Math.PI + 2 * a0;
  return [...Array.from({ length: n }, (_, i) => polar(cx, cy, r, a0 - (span * i) / (n - 1))), [cx - 0.78 * r, cy + 2.5 * r], [cx + 0.78 * r, cy + 2.5 * r]];
};
/** keyhole whose visual centre sits at (cx, cy) */
const keyhole = (cx, cy, r, tone = "accent", alpha = 1) => fillPoly(keyholePts(cx, cy - 0.75 * r, r), tone, alpha);
/** cog outline: n trapezoid teeth between root radius r and tip radius R */
export const gearPts = (cx, cy, R, r, n, rot = 0) => Array.from({ length: n }, (_, i) => {
  const a = rot + (i * TAU) / n, s = TAU / n;
  return [polar(cx, cy, r, a), polar(cx, cy, R, a + s * 0.12), polar(cx, cy, R, a + s * 0.42), polar(cx, cy, r, a + s * 0.54), polar(cx, cy, r, a + s * 0.77)];
}).flat();
/** fine crosshatch inside a polygon (two hatch passes) */
const xhatch = (pts, gap, w, tone = "ink", a = 45) => [hatch(pts, a, gap, w, tone), hatch(pts, a - 90, gap, w, tone)];

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 0.8, "ink", 71 + i, 0.2)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.35, "ink", 81 + i, 0.15)));
  if (ink) { // key bitting: irregular pin ticks standing inside the inner line
    const bits = [1.2, 2.6, 1.8, 3.1, 1.4, 2.2, 2.9, 1.6], ticks = [];
    for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, FRAME_IN, 46)) {
      const horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, n = Math.round(len / 5), inward = horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? 1 : -1);
      for (let k = 0; k <= n; k++) {
        const t = (len * k) / n, l = bits[k % bits.length], p = horiz ? [x0 + t, y0] : [x0, y0 + t];
        if (Math.abs(horiz ? p[0] - W / 2 : p[1] - H / 2) < 14) continue;
        ticks.push(horiz ? [p, [p[0], p[1] + inward * l]] : [p, [p[0] + inward * l, p[1]]]);
      }
    }
    out.push(strokes(ticks, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) { // escutcheon: oval lock plate, keyhole, two screws
    const plate = ellipsePts(0, 0, 8.6, 4.4, 0, 33).slice(0, -1);
    out.push(...place([
      fillPoly(plate, "paper"), ...(ink ? xhatch(plate, 1.3, 0.3, "mid") : []), polyLine(plate, 0.5, "ink", 1, true),
      ...(ink ? [disc(0, 0, 2.6, "paper"), disc(-5.6, 0, 1.3, "paper"), disc(5.6, 0, 1.3, "paper")] : []),
      keyhole(0, 0, 1.2, ink ? "ink" : "accent"),
      ringLine(-5.6, 0, 0.85, 0.3), ringLine(5.6, 0, 0.85, 0.3), strokes([[[-6.2, -0.4], [-5, 0.4]], [[5, -0.4], [6.2, 0.4]]], 0.3),
    ], x, y, a));
  }
  return out;
};

const corner = (ink) => () => {
  const big = gearPts(24, 24, 10.4, 8.8, 12, 0.08), small = gearPts(33.6, 33.6, 4.7, 3.7, 7, 0.32);
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 0.8), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.35),
    seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 0.8), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.35),
    fillPoly(small, "paper"), ...(ink ? [hatch(small, 0, 1.1, 0.3, "mid")] : []), polyLine(small, 0.45, "ink", 1, true),
    disc(33.6, 33.6, 1.5, "paper"), ringLine(33.6, 33.6, 1.5, 0.3), disc(33.6, 33.6, 0.7, "accent"),
    fillPoly(big, "paper"), ...(ink ? xhatch(big, 1.1, 0.3, "mid") : []), polyLine(big, 0.6, "ink", 1, true),
    disc(24, 24, 6.6, "paper"), ringLine(24, 24, 6.6, 0.4, ink ? "ink" : "accent"),
    ...(ink ? [tickRing(24, 24, 5.1, 6, 24, 0.3)] : [ringLine(24, 24, 5.4, 0.3, "ink")]),
    keyhole(24, 24, 1.6, ink ? "ink" : "accent"),
    ...(ink ? [dotArc(24, 24, 13.4, 0.35, 1.22, 7, 0.3)] : []),
  ]);
};

const band = (ink) => () => {
  const r = rng(4458), out = [], cx = 306, y = 9;
  const xs = []; for (let x = 68; x <= 544; x += 8) if (Math.abs(x - cx) > 22) xs.push(x);
  const tops = xs.map(() => 1.6 + Math.round(r() * 4) * 0.9), lows = xs.map(() => 1 + Math.round(r() * 2) * 0.8);
  out.push(seg([[64, y], [cx - 18, y]], 0.35, "ink", 0.35), seg([[cx + 18, y], [548, y]], 0.35, "ink", 0.35));
  if (ink) out.push(seg([[64, y + 1.6], [cx - 18, y + 1.6]], 0.3, "mid", 0.35), seg([[cx + 18, y + 1.6], [548, y + 1.6]], 0.3, "mid", 0.35));
  out.push(strokes(xs.map((x, i) => [[x, y - 0.6], [x, y - 0.6 - tops[i]]]), 0.45, "ink", 0.35));
  out.push(strokes(xs.map((x, i) => [[x, y + 0.6], [x, y + 0.6 + lows[i]]]), 0.45, "accent", 0.42));
  if (ink) out.push(dots(xs.map((x, i) => [x, y - 1.4 - tops[i]]), 0.45, "ink", 0.35));
  // centre: escutcheon plate with a keyhole, a pair of thin gears below it
  const plate = ellipsePts(cx, y + 1, 12, 6.2, 0, 41).slice(0, -1);
  out.push(polyLine(plate, 0.45, "ink", 0.4, true), keyhole(cx, y + 1, 2, "accent", 0.42));
  if (ink) out.push(polyLine(ellipsePts(cx, y + 1, 9.6, 4.4, 0, 33).slice(0, -1), 0.3, "mid", 0.35, true));
  out.push(polyLine(gearPts(cx - 6, 30, 9, 7.6, 13, 0.1), 0.35, "ink", 0.28, true), ringLine(cx - 6, 30, 2.8, 0.35, "ink", 0.28),
    polyLine(gearPts(cx + 7, 37.5, 5.4, 4.4, 8, 0.2), 0.35, "ink", 0.28, true), disc(cx - 6, 30, 1.1, "accent", 0.3));
  return out;
};

/** key pointing up (local coords): bow below, notched bit at the top right */
const keyShape = () => ({
  stem: [[-2.6, 15.5], [-2.6, 13.6], [-4.6, 13.6], [-4.6, 10.4], [-2.6, 10.4], [-2.6, -32], [12, -32], [12, -27.4], [8.4, -27.4], [8.4, -24],
    [12, -24], [12, -18.4], [2.6, -18.4], [2.6, 10.4], [4.6, 10.4], [4.6, 13.6], [2.6, 13.6], [2.6, 15.5]],
  bow: [0, 26, 10, 4.6],
});
/** narrow blade pointing up (local coords) */
const bladeShape = () => ({
  blade: [[0, -37.5], [2.3, -29], [3.3, 12], [-3.3, 12], [-2.3, -29]],
  guard: [[-11.5, 12], [11.5, 12], [9.5, 15.6], [-9.5, 15.6]],
  grip: [[-2.2, 15.6], [2.2, 15.6], [2.2, 28.6], [-2.2, 28.6]],
});

const sigil = (ink) => () => {
  const k = keyShape(), b = bladeShape(), [bx, by, bR, br] = k.bow;
  const key = [
    ink ? fillPoly(k.stem, "paper") : fillPoly(k.stem, "accent"), ...(ink ? [hatch(k.stem, 0, 2.1, 0.9, "ink")] : []), polyLine(k.stem, 1.1, "ink", 1, true),
    ink ? disc(bx, by, bR, "paper") : disc(bx, by, bR, "accent"), ...(ink ? [hatch(Array.from({ length: 24 }, (_, i) => polar(bx, by, bR, (i * TAU) / 24)), 0, 2.1, 0.9, "ink")] : []),
    disc(bx, by, br, "paper"), ringLine(bx, by, bR, 1.3), ringLine(bx, by, br, 0.9),
  ];
  const blade = [
    fillPoly(b.blade, "paper"), polyLine(b.blade, 1.2, "ink", 1, true), seg([[0, -27], [0, 9]], 0.9),
    ...(ink ? [hatch([[-3.3, 12], [-2.3, -29], [0, -37.5], [0, 12]], 0, 1.9, 0.9, "ink")] : []),
    fillPoly(b.guard, "ink"), fillPoly(b.grip, "ink"), strokes([[[-2.2, 19.4], [2.2, 19.4]], [[-2.2, 22.6], [2.2, 22.6]], [[-2.2, 25.8], [2.2, 25.8]]], 0.9, "paper"),
    disc(0, 32.2, 3.4, ink ? "paper" : "accent"), ringLine(0, 32.2, 3.4, 1), ...(ink ? [disc(0, 32.2, 1.2, "ink")] : []),
  ];
  return [
    ...(ink ? [dotArc(50, 50, 48, 0, TAU * (47 / 48), 48, 0.55, "ink")] : []),
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), tickRing(50, 50, 41.6, 43.2, 48, 0.9, "ink", 1, 0, 6, 44.2),
    ...place(key, 50, 50, Math.PI / 4), ...place(blade, 50, 50, -Math.PI / 4),
    disc(50, 15.5, 1.5, "accent"), disc(50, 84.5, 1.5, "accent"),
  ];
};

const mark = (ink) => () => [ringLine(5, 5, 4.2, 0.55), ...(ink ? [ringLine(5, 5, 3.2, 0.47, "mid")] : []), keyhole(5, 5, 1.15, "accent")];

const ornament = (ink) => () => {
  const plate = ellipsePts(30, 10, 8.6, 6.2, 0, 41).slice(0, -1), inner = ellipsePts(30, 10, 6.4, 4.2, 0, 33).slice(0, -1);
  const cog = (x) => [fillPoly(gearPts(x, 10, 3.5, 2.75, 8, 0.2), "paper"), polyLine(gearPts(x, 10, 3.5, 2.75, 8, 0.2), 0.5, "ink", 1, true), disc(x, 10, 0.9, "accent")];
  return [
    seg([[3, 10], [9, 10]], 0.6), seg([[51, 10], [57, 10]], 0.6), seg([[17.4, 10], [21.4, 10]], 0.5), seg([[38.6, 10], [42.6, 10]], 0.5),
    ...cog(13.8), ...cog(46.2), ...(ink ? [ringLine(13.8, 10, 1.7, 0.5), ringLine(46.2, 10, 1.7, 0.5)] : []),
    fillPoly(plate, "paper"), ...(ink ? xhatch(plate, 1.2, 0.5, "mid") : []), ...(ink ? [fillPoly(inner, "paper")] : []),
    polyLine(plate, 0.8, "ink", 1, true), polyLine(inner, 0.5, ink ? "ink" : "accent", 1, true), keyhole(30, 10, 1.8, ink ? "ink" : "accent"),
  ];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 30).map((s) => ({
  x: s.x, y: s.y,
  items: place(s.k % 2 === 0
    ? [keyhole(0, 0, 0.8, "accent"), ...(ink ? [ringLine(0, 0, 2.2, 0.3)] : [])]
    : [disc(0, 0, 0.6, "accent"), ...(ink ? [strokes([[[-1.8, 0], [-1.1, 0]], [[1.1, 0], [1.8, 0]]], 0.3)] : [])], s.x, s.y, SIDE_ANGLE[s.side]),
}));

/** a row of rooftops from x0 to x1: outline points, gable roofs (for hatching) and window rectangles */
const skyline = (r, x0, x1, yTop, yVar, bottom, scale) => {
  const pts = [[x0, bottom]], roofs = [], wins = [];
  for (let x = x0; x < x1;) {
    const kind = Math.floor(r() * 4), w = (kind === 2 ? 30 + r() * 18 : 34 + r() * 50) * scale, top = yTop + r() * yVar - (kind === 2 ? 20 * scale : 0), xe = Math.min(x1, x + w);
    pts.push([x, top]);
    if (kind === 0) { const c = x + (xe - x) * 0.68; pts.push([c, top], [c, top - 15 * scale], [c + 7 * scale, top - 15 * scale], [c + 7 * scale, top]); }
    else if (kind === 1) { const peak = [(x + xe) / 2, top - (xe - x) * 0.42]; pts.push(peak); roofs.push([[x, top], peak, [xe, top]]); }
    else if (kind === 2) { // tower with a pointed spire
      const m = (x + xe) / 2, tw = Math.min(14 * scale, (xe - x) / 3);
      pts.push([m - tw, top], [m - tw, top - 34 * scale], [m, top - 62 * scale], [m + tw, top - 34 * scale], [m + tw, top]);
      roofs.push([[m - tw, top - 34 * scale], [m, top - 62 * scale], [m + tw, top - 34 * scale]]);
    } else { const s = x + (xe - x) * 0.45; pts.push([s, top], [s, top - 10 * scale]); }
    pts.push([xe, kind === 3 ? top - 10 * scale : top]);
    for (let k = 0; k < 3; k++) if (r() < 0.55) {
      const wx = x + 6 + r() * Math.max(1, xe - x - 16), wy = top + 10 + r() * 60;
      if (wy < bottom - 10) wins.push([[wx, wy], [wx + 4.5, wy], [wx + 4.5, wy + 6], [wx, wy + 6]]);
    }
    x = xe;
  }
  pts.push([x1, bottom]);
  return { pts, roofs, wins };
};

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const r = rng(W * 11 + H), out = [], A = ink ? "ink" : "accent", Wt = ink ? "mid" : "wash";
  const far = skyline(r, -20, W + 20, H * 0.58, H * 0.1, H + 20, 1.25), near = skyline(r, -20, W + 20, H * 0.75, H * 0.08, H + 20, 1);
  const gx = W * 0.8, gy = H * 0.19, gR = 150, sx = gx - 172, sy = gy + 118, sR = 72;
  const g1 = gearPts(gx, gy, gR, gR - 13, 22, 0.05), g2 = gearPts(sx, sy, sR, sR - 13, 11, 0.2);
  const mx = W * 0.2, my = H * 0.15;
  // soft: moon, the two gear bodies, the far and near rooftops
  if (ink) out.push(hatch(Array.from({ length: 32 }, (_, i) => polar(mx, my, 44, (i * TAU) / 32)), 45, 2.6, 0.4, "mid"),
    hatch(g1, 30, 3.2, 0.45, "mid"), hatch(g2, -30, 3.2, 0.45, "mid"), hatch(far.pts, 70, 3.2, 0.4, "mid"), ...xhatch(near.pts, 3.4, 0.45, "ink"));
  else out.push(disc(mx, my, 60, "wash", 0.3), disc(mx, my, 44, "accent", 0.45), fillPoly(g1, "wash", 0.32), fillPoly(g2, "wash", 0.32),
    disc(gx, gy, 34, "accent", 0.5), disc(sx, sy, 18, "accent", 0.5), fillPoly(far.pts, "wash", 0.45), fillPoly(near.pts, "accent", 0.58));
  // windows: knocked out of the near rooftops
  out.push(...near.wins.map((w) => (ink ? polyLine(w, 0.4, "ink", 1, true) : fillPoly(w, "paper"))));
  // moon: rings and a dashed halo
  out.push(ringLine(mx, my, 44, 0.9, A), ringLine(mx, my, 52, 0.35, A), dashArc(mx, my, 66, 0, TAU, 4, 5, 0.5, A));
  // lock gears: outlines, rims, spokes, keyhole hubs
  for (const [cx, cy, R, pts, n, hub] of [[gx, gy, gR, g1, 6, 34], [sx, sy, sR, g2, 5, 18]]) {
    out.push(polyLine(pts, 1, A, 1, true), ringLine(cx, cy, R - 24, 0.5, A), ringLine(cx, cy, hub, 0.8, A), ringLine(cx, cy, hub - 5, 0.35, A));
    out.push(strokes(Array.from({ length: n }, (_, i) => { const a = 0.3 + (i * TAU) / n; return [[polar(cx, cy, hub, a - 0.08), polar(cx, cy, R - 24, a - 0.03)], [polar(cx, cy, hub, a + 0.08), polar(cx, cy, R - 24, a + 0.03)]]; }).flat(), 0.6, A));
    out.push(keyhole(cx, cy, hub * 0.22, A));
  }
  // rooftops: outlines and fine hatching on the roof slopes
  out.push(polyLine(far.pts, 0.45, A), polyLine(near.pts, 0.7, A));
  out.push(...far.roofs.map((p) => hatch(p, 60, 2.2, 0.3, A)), ...near.roofs.map((p) => hatch(p, -60, 1.8, 0.3, A)));
  // stars over the roofs
  const sky = (p) => p[1] < H * 0.56 && Math.hypot(p[0] - gx, p[1] - gy) > gR + 6 && Math.hypot(p[0] - sx, p[1] - sy) > sR + 6 && Math.hypot(p[0] - mx, p[1] - my) > 70;
  const field = []; for (let t = 0; field.length < 120 && t < 3000; t++) { const p = [CLIP_IN + r() * (W - 2 * CLIP_IN), CLIP_IN + r() * (H * 0.56)]; if (sky(p)) field.push(p); }
  out.push(dots(field.filter((_, k) => k % 3 === 0), 1, A), dots(field.filter((_, k) => k % 3 !== 0), 0.55, Wt));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page): tiny crosshatch crosses.
const texture = () => () => ({ w: 40, h: 40, items: [
  strokes([[[5, 6], [8, 9]], [[8, 6], [5, 9]]], 0.3, "accent", 0.07), strokes([[[26, 27], [29, 30]], [[29, 27], [26, 30]]], 0.3, "ink", 0.05),
  disc(33, 11, 0.4, "wash", 0.06),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
