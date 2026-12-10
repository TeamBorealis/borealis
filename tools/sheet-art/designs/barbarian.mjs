// Barbarian: stone and storm. A rough-cut stone border tied with knotted cord, rough stone blocks lashed into the
// corners, a storm ridge over the header, a single peak split by a lightning crack as the sigil, and storm clouds,
// lightning and a jagged ridge line behind the sheet. Generic landscape and weather shapes only.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, SIDE_ANGLE, arcLine, deg, disc, dots, edgeSlots, fillPoly, hatch, line, midSides, place,
  polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "barbarian", name: "Barbarian", accent: "#9A4A2A", wash: "#56606A", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Barbarian"] },
  motif: "Rough-cut stone edge, knotted cord, storm ridge, split peak",
};

// ---- local helpers
/** rough-cut run: a straight side broken into slightly crooked, chipped facets (crisp corners) */
const roughRun = ([[x0, y0], [x1, y1]], seed, step = 12, amp = 0.5) => {
  const r = rng(seed), len = Math.hypot(x1 - x0, y1 - y0), ux = (x1 - x0) / len, uy = (y1 - y0) / len, n = Math.max(1, Math.round(len / step));
  const at = (t, off) => [x0 + ux * t - uy * off, y0 + uy * t + ux * off], pts = [];
  for (let k = 0; k <= n; k++) {
    const edge = k === 0 || k === n, t = (len * k) / n + (edge ? 0 : (r() - 0.5) * step * 0.4), off = edge ? 0 : (r() - 0.5) * 2 * amp;
    pts.push(at(t, off));
    if (!edge && r() < 0.22) pts.push(at(t + 1.1, off + (r() < 0.5 ? 1 : -1) * 0.9), at(t + 2.2, off)); // a chip
  }
  return pts;
};
/** irregular stone outline around (cx, cy) */
const stonePts = (cx, cy, r, seed, n = 7, rot = 0) => {
  const g = rng(seed);
  return Array.from({ length: n }, (_, i) => { const a = rot + (i * 2 * Math.PI) / n + (g() - 0.5) * 0.5, k = r * (0.78 + g() * 0.3); return [cx + Math.cos(a) * k, cy + Math.sin(a) * k]; });
};
/** zigzag lightning polyline from a to b in n steps, jitter j sideways */
const boltLine = (r, [ax, ay], [bx, by], n, j) => Array.from({ length: n + 1 }, (_, i) => {
  const t = i / n, side = i === 0 || i === n ? 0 : (i % 2 ? 1 : -1) * j * (0.6 + r() * 0.6);
  const dx = bx - ax, dy = by - ay, l = Math.hypot(dx, dy);
  return [ax + dx * t - (dy / l) * side, ay + dy * t + (dx / l) * side];
});
/** midpoint-displacement ridge through key points */
const ridge = (r, keys, depth, amp) => {
  let pts = keys;
  for (let d = 0; d < depth; d++) {
    const nxt = [pts[0]];
    for (let i = 1; i < pts.length; i++) {
      const [a, b] = [pts[i - 1], pts[i]];
      nxt.push([(a[0] + b[0]) / 2 + (r() - 0.5) * amp * 0.4, (a[1] + b[1]) / 2 + (r() - 0.5) * amp], b);
    }
    pts = nxt; amp *= 0.55;
  }
  return pts;
};
/** cloud bank: scalloped top from a row of circles, gently waving flat base */
const cloudBank = (circles, x0, x1, base, wave = 5) => {
  const xs = Array.from({ length: 90 }, (_, i) => x0 + ((x1 - x0) * i) / 89);
  const top = xs.map((x) => {
    let y = base;
    for (const [cx, cy, rr] of circles) if (Math.abs(x - cx) < rr) y = Math.min(y, cy - Math.sqrt(rr * rr - (x - cx) ** 2));
    return [x, y];
  });
  const bottom = xs.map((x) => [x, base + wave * Math.sin(x / 37)]).reverse();
  return [...top, ...bottom];
};
/** a knot in the cord: a figure-eight along x, with short bindings either side (local coords, side along x) */
const knot = (w, tone, ink) => {
  const loop = Array.from({ length: 40 }, (_, i) => { const t = (i * 2 * Math.PI) / 40; return [5.6 * Math.sin(t), 2.7 * Math.sin(2 * t)]; });
  return [
    disc(0, 0, 3.4, "paper"),
    line(loop, w, "ink", 0, 0, 1, true),
    strokes([[[-8.6, -2.2], [-7.6, 2.2]], [[-7.2, -2.2], [-6.2, 2.2]], [[6.2, -2.2], [7.2, 2.2]], [[7.6, -2.2], [8.6, 2.2]]], 0.45, ink ? "ink" : "accent"),
    fillPoly(stonePts(0, 0, 1.6, 5, 5), "accent"),
    ...(ink ? [polyLine(stonePts(0, 0, 1.6, 5, 5), 0.3, "ink", 1, true)] : []),
  ];
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((run, i) => out.push(seg(roughRun(run, 91 + i), 1.2, "ink")));
  sideRuns(W, H, FRAME_IN, 40).forEach((run, i) => out.push(line(run, 0.45, "ink", 81 + i, 0.3)));
  if (ink) { // chisel marks: short, uneven diagonal cuts along the inside of the stone edge
    const cuts = [];
    sideRuns(W, H, FRAME_OUT, 46).forEach(([[x0, y0], [x1, y1]], i) => {
      const r = rng(300 + i), horiz = y0 === y1, len = horiz ? x1 - x0 : y1 - y0, inward = horiz ? (y0 < H / 2 ? 1 : -1) : (x0 < W / 2 ? 1 : -1);
      for (let t = 2; t < len; t += 3.2 + r() * 2.4) {
        if (Math.abs((horiz ? x0 : y0) + t - (horiz ? W / 2 : H / 2)) < 14) continue;
        const a = 1.4, l = 1.2 + r() * 1.2, p = horiz ? [x0 + t, y0 + inward * a] : [x0 + inward * a, y0 + t];
        cuts.push(horiz ? [p, [p[0] + l * 0.6, p[1] + inward * l]] : [p, [p[0] + inward * l, p[1] + l * 0.6]]);
      }
    });
    out.push(strokes(cuts, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) out.push(...place(knot(0.7, "ink", ink), x, y, a));
  return out;
};

const corner = (ink) => () => {
  const stone = [[13.2, 19], [15.5, 14.6], [20, 13.2], [24.5, 14.8], [28.6, 13.8], [30.4, 18.6], [29.2, 23], [30, 27.4], [25.6, 30.2], [20.4, 29], [16, 30], [13.4, 25.6]];
  const chip = [[24.5, 14.8], [28.6, 13.8], [30.4, 18.6], [26, 19.4]];
  return toCorner([
    seg([[30, FRAME_OUT], [40.5, FRAME_OUT]], 1.2), seg([[30, FRAME_IN], [40.5, FRAME_IN]], 0.45),
    seg([[FRAME_OUT, 30], [FRAME_OUT, 40.5]], 1.2), seg([[FRAME_IN, 30], [FRAME_IN, 40.5]], 0.45),
    // cord lashings where the frame lines leave the stone, with a loose knotted end
    strokes([[[33, 18.4], [34.4, 27.6]], [[35, 18.4], [36.4, 27.6]], [[18.4, 33], [27.6, 34.4]], [[18.4, 35], [27.6, 36.4]]], 0.5, ink ? "ink" : "accent"),
    fillPoly(stonePts(35.4, 35.4, 1.7, 21, 6), "accent"), fillPoly(stonePts(38.2, 32.4, 1, 22, 5), "ink"), fillPoly(stonePts(32.4, 38.2, 1, 23, 5), "ink"),
    fillPoly(stone, "paper"),
    ...(ink ? [hatch(stone, -45, 1.5, 0.3, "mid"), fillPoly(chip, "ink")] : [fillPoly(chip, "accent")]),
    polyLine(stone, 1.0, "ink", 1, true),
    seg([[24.5, 14.8], [22.6, 18.4], [24, 21], [21.6, 24.6]], 0.45), seg([[13.4, 25.6], [17, 24.4], [18.6, 26.6]], 0.4), seg([[26, 19.4], [29.2, 23]], 0.4),
  ]);
};

const band = (ink) => () => {
  const r = rng(4242), keys = [[64, 12], [110, 8], [150, 11], [196, 6], [240, 10], [278, 7], [306, 2.5], [334, 7.5], [372, 10], [414, 5.5], [462, 10], [506, 7], [548, 12]];
  const crest = ridge(r, keys, 3, 4);
  const out = [line(crest, 0.5, "ink", 0, 0, 0.35)];
  if (ink) { // a second, lower ridge and slope strokes falling from the peaks
    out.push(line(crest.map(([x, y]) => [x, y + 2.4]), 0.3, "mid", 0, 0, 0.35));
    out.push(strokes(keys.slice(1, -1).map(([x, y]) => [[x + 1, y + 1.2], [x + 5, y + 5.2]]), 0.3, "ink", 0.35));
  }
  // storm over the central peak: a small bolt, rain dots
  const bolt = [[318, 0.6], [322, 0.6], [316.5, 4.6], [319.5, 4.6], [309, 10.5], [313, 5.6], [310, 5.6]];
  out.push(fillPoly(bolt, "accent", 0.45));
  const rain = Array.from({ length: 22 }, (_, i) => { const x = 80 + i * 21 + r() * 8; return [x, 2 + r() * 2]; }).filter(([x]) => Math.abs(x - 306) > 24);
  out.push(dots(rain, 0.55, ink ? "ink" : "accent", 0.4));
  out.push(...[[96, 5.5], [254, 4.5], [430, 3.2], [530, 5]].map(([x, y]) => fillPoly(stonePts(x, y + 9, 1.4, x, 5), "accent", 0.35)));
  return out;
};

const sigil = (ink) => () => {
  const crack = [[50, 25], [47, 36], [53.4, 45], [47.6, 56], [51.6, 66], [50, 76]];
  const leftEdge = [[17, 76], [29, 57], [35, 52], [43, 36]], rightEdge = [[57, 37], [63, 45], [70, 54], [83, 76]];
  const left = [...leftEdge, ...crack, [50, 76]].map(([x, y]) => [x - 2.6, y]);
  const right = [...crack.slice(0, 1), ...rightEdge, ...crack.slice(1).reverse()].map(([x, y]) => [x + 2.6, y]);
  const bolt = [[57, 11], [62.5, 11], [56.6, 19.5], [60.4, 19.5], [49.6, 30.5], [52.4, 22], [48.6, 22]];
  return [
    ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9),
    ...(ink ? [tickRing(50, 50, 41.6, 43.4, 48, 0.9, "ink", 1, deg(4), 3, 44.4), hatch(right, -50, 2.6, 0.9, "mid")] : []),
    fillPoly(left, "accent"), polyLine(left, 1.3, "ink", 1, true), polyLine(right, 1.3, "ink", 1, true),
    seg([[64.6, 46.5], [70.2, 51], [68.2, 60]], 0.9),
    polyLine(bolt, 3, "paper", 1, true), fillPoly(bolt, "ink"),
    // flying rock chips from the strike
    fillPoly([[39, 22], [42.4, 20.6], [41.4, 24]], "ink"), fillPoly([[64, 26], [67.6, 27.4], [64.6, 29.4]], "accent"),
    seg([[20, 76], [80, 76]], 1.6), seg([[25, 81], [75, 81]], 0.9),
    fillPoly(stonePts(31, 85.4, 2.6, 7, 6), "accent"), fillPoly(stonePts(69, 85.4, 2.6, 8, 6), "accent"), fillPoly(stonePts(50, 86.4, 1.8, 9, 5), "ink"),
  ];
};

const mark = (ink) => () => {
  const peak = [[0.8, 8.6], [5, 1.4], [9.2, 8.6]], crack = [[5, 2.2], [4.2, 4.4], [5.6, 6.2], [4.8, 8.6]];
  return [
    ...(ink ? [fillPoly([...crack, [9.2, 8.6]], "ink")] : []),
    polyLine(peak, 0.55, "ink", 1, true), seg(crack, 0.6, ink ? "paper" : "accent"),
  ];
};

const ornament = (ink) => () => {
  const stone = [[24.5, 9], [27.5, 4.2], [33, 3.8], [36, 8.4], [34.6, 14.8], [29.6, 16.4], [25.4, 14]];
  const loopL = Array.from({ length: 24 }, (_, i) => { const t = (i * 2 * Math.PI) / 24; return [15 + 2.6 * Math.cos(t), 10 + 2 * Math.sin(t)]; });
  const loopR = loopL.map(([x, y]) => [60 - x, y]);
  return [
    line([[3, 10], [7, 9.2], [11, 10.8], [12.6, 10]], 0.7), line([[57, 10], [53, 9.2], [49, 10.8], [47.4, 10]], 0.7),
    line(loopL, 0.7, "ink", 0, 0, 1, true), line(loopR, 0.7, "ink", 0, 0, 1, true),
    seg([[17.6, 10], [24.5, 10]], 0.7), seg([[42.4, 10], [35.6, 10]], 0.7),
    strokes([[[19.6, 7.6], [20.6, 12.4]], [[21.4, 7.6], [22.4, 12.4]], [[37.6, 7.6], [38.6, 12.4]], [[39.4, 7.6], [40.4, 12.4]]], 0.5, ink ? "ink" : "accent"),
    fillPoly(stone, "paper"), ...(ink ? [hatch(stone, 45, 1.3, 0.5, "mid")] : []), polyLine(stone, 0.9, "ink", 1, true),
    fillPoly([[31.8, 4.8], [33.6, 4.8], [30.8, 9.4], [32.6, 9.4], [28, 15], [29.6, 10.6], [28.2, 10.6]], ink ? "ink" : "accent"),
  ];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 30).map((s) => ({
  x: s.x, y: s.y,
  items: place(s.k % 2 === 0
    ? [fillPoly(stonePts(0, 0, 1.9, 11 + s.k, 6), "accent"), ...(ink ? [polyLine(stonePts(0, 0, 1.9, 11 + s.k, 6), 0.3, "ink", 1, true)] : [])]
    : [strokes([[[-1.6, -1.4], [-0.6, 1.4]], [[0.6, -1.4], [1.6, 1.4]]], 0.4, ink ? "ink" : "accent")], s.x, s.y, SIDE_ANGLE[s.side]),
}));

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], r = rng(W * 11 + H), A = ink ? "ink" : "accent", Wt = ink ? "mid" : "wash";
  // storm clouds: a high bank and a lower, heavier one
  const circ = (y, rMin, rMax, step, seed) => { const g = rng(seed), c = []; for (let x = -20; x < W + 60; x += step * (0.8 + g() * 0.4)) c.push([x, y + (g() - 0.5) * 18, rMin + g() * (rMax - rMin)]); return c; };
  const c1 = circ(H * 0.13, 30, 58, 62, 17), c2 = circ(H * 0.25, 26, 50, 70, 23).filter(([x]) => x > W * 0.25);
  const bank1 = cloudBank(c1, 0, W, H * 0.17, 6), bank2 = cloudBank(c2, W * 0.24, W, H * 0.28, 5);
  // far ridge and near ridge (the near one has the split peak)
  const far = ridge(r, [[0, H * 0.6], [W * 0.12, H * 0.53], [W * 0.24, H * 0.58], [W * 0.36, H * 0.47], [W * 0.5, H * 0.56], [W * 0.62, H * 0.5], [W * 0.76, H * 0.57], [W * 0.88, H * 0.48], [W, H * 0.55]], 4, 26);
  const nearKeys = [[0, H * 0.75], [W * 0.1, H * 0.69], [W * 0.21, H * 0.74], [W * 0.33, H * 0.65], [W * 0.43, H * 0.71], [W * 0.56, H * 0.56], [W * 0.66, H * 0.69], [W * 0.78, H * 0.66], [W * 0.9, H * 0.75], [W, H * 0.7]];
  const near = ridge(r, nearKeys, 4, 22), peak = nearKeys[5];
  const farPoly = [...far, [W, H], [0, H]], nearPoly = [...near, [W, H], [0, H]];
  if (ink) out.push(hatch(bank1, 0, 3.4, 0.5, "mid"), hatch(bank2, 0, 3.4, 0.5, "mid"), hatch(farPoly, 60, 4, 0.5, "mid"), hatch(nearPoly, -38, 2.8, 0.5, "ink"));
  else out.push(fillPoly(bank1, "wash", 0.7), fillPoly(bank2, "wash", 0.6), fillPoly(farPoly, "wash", 0.5), fillPoly(nearPoly, "accent", 0.55));
  // cloud outlines and inner curls
  out.push(polyLine(bank1.slice(0, 90), 0.8, Wt), polyLine(bank2.slice(0, 90), 0.8, Wt));
  for (const [cx, cy, rr] of [...c1, ...c2].filter((_, i) => i % 2 === 0)) out.push(arcLine(cx, cy + rr * 0.55, rr * 0.55, deg(200), deg(320), 0.5, Wt));
  // rain under the low bank
  const rain = [];
  for (let i = 0; i < 150; i++) { const x = W * 0.25 + r() * W * 0.8, y = H * 0.3 + r() * H * 0.2; rain.push([[x, y], [x - 4, y + 11]]); }
  out.push(strokes(rain, 0.4, Wt));
  // ridge lines, strata and the crack through the great peak
  out.push(line(far, 0.7, Wt), line(near, 1.1, A));
  for (const d of [16, 34, 58]) {
    const strata = near.map(([x, y]) => [x, y + d]), pairs = [];
    for (let i = 1; i < strata.length; i++) if (r() < 0.55) pairs.push([strata[i - 1], strata[i]]);
    out.push(strokes(pairs, 0.45, A));
  }
  const crack = boltLine(r, peak, [peak[0] + 8, H], 9, 9);
  out.push(polyLine(crack, 1.4, "paper"), polyLine(crack.map(([x, y]) => [x + 2.2, y]), 0.6, A));
  // lightning: one bolt into the split peak, two into the far ridge
  const bolts = [[[peak[0] + 40, H * 0.27], peak, 7, 10], [[W * 0.16, H * 0.18], [W * 0.1, H * 0.55], 8, 9], [[W * 0.84, H * 0.29], [W * 0.88, H * 0.49], 6, 8]];
  for (const [a, b, n, j] of bolts) {
    const main = boltLine(r, a, b, n, j), mid = main[Math.floor(n / 2)];
    out.push(polyLine(main, 2.6, A), polyLine(boltLine(r, mid, [mid[0] + (r() < 0.5 ? -1 : 1) * 36, mid[1] + 60], 4, 6), 0.9, A));
  }
  // scattered stones along the foot of the page
  for (let i = 0; i < 26; i++) { const x = CLIP_IN + r() * (W - 2 * CLIP_IN), y = H - CLIP_IN - 4 - r() * 70; out.push(polyLine(stonePts(x, y, 3 + r() * 4, i + 50, 6), 0.5, A, 1, true)); }
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage.
const texture = () => () => ({ w: 48, h: 40, items: [
  fillPoly([[6, 8], [8.4, 7], [7.6, 9.6]], "accent", 0.07), seg([[26, 22], [29, 21], [31, 22.6]], 0.3, "ink", 0.05),
  fillPoly([[38, 33], [40, 32.4], [39.4, 34.6]], "wash", 0.07), seg([[12, 30], [15.5, 29.4]], 0.3, "light", 0.3),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
