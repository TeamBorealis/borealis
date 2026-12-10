// Bard: flowing stave lines and string curls. Three-line stave corners that round the frame, string-curl scrolls
// mid-side, a sweeping stave across the header, a tuning fork in a crescent as the sigil, and sweeping staves with
// notes-as-dots behind the sheet. Generic shapes drawn from scratch (no notation glyphs, no instrument shapes).
import {
  CLIP_IN, FRAME_IN, FRAME_MID, FRAME_OUT, SIDE_ANGLE, TAU, arcLine, deg, disc, dots, edgeSlots, fillPoly, hatch, line, midSides,
  pen, place, polar, polyLine, ringLine, rng, seg, sideRuns, strokes, tickRing, toCorner,
} from "./common.mjs";

export const design = {
  key: "bard", name: "Bard", accent: "#7A3E6E", wash: "#3E5C76", maxOpacity: 0.22, inkMaxOpacity: 0.16,
  match: { classNames: ["Bard"] },
  motif: "Flowing stave lines, string curls, notes as dots",
};

/** a string curl: a tightening spiral, as centreline points */
const curl = (cx, cy, r0, turns, a0, dir = 1, n = 30) => Array.from({ length: n }, (_, i) => { const t = i / (n - 1); return polar(cx, cy, r0 * (1 - 0.78 * t), a0 + dir * t * turns * TAU); });
/** n parallel wavy lines (a stave) along y = y0 + amp sin(...), spacing gap, from x0 to x1 */
const stave = (x0, x1, y0, amp, gap, n, ph = 0, k = 90) => Array.from({ length: n }, (_, j) =>
  Array.from({ length: 41 }, (_, i) => { const x = x0 + ((x1 - x0) * i) / 40; return [x, y0 + amp * Math.sin(x / k + ph) + j * gap]; }));

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 40).forEach((r, i) => out.push(line(r, 1.0, "ink", 111 + i, 0.3)));
  sideRuns(W, H, FRAME_IN, 40).forEach((r, i) => out.push(line(r, 0.45, "ink", 121 + i, 0.25)));
  if (ink) sideRuns(W, H, FRAME_MID, 40).forEach((r) => out.push(seg(r, 0.3, "mid"))); // the middle stave line
  for (const [x, y, a] of midSides(W, H)) // two string curls back to back, opening along the side
    out.push(...place([disc(0, 0, 4.6, "paper"), pen(curl(-1.2, 0, 3.6, 1.1, 0, -1), 0.9, 131, "ink", 0.7, 0), pen(curl(1.2, 0, 3.6, 1.1, Math.PI, -1), 0.9, 132, "ink", 0.7, 0),
      disc(0, 0, 1.1, "accent"), ...(ink ? [dots([[-5.6, 0], [5.6, 0]], 0.5, "ink")] : [])], x, y, a + Math.PI / 2));
  return out;
};

const corner = (ink) => () => toCorner([
  // three stave arcs round the corner, joining the outer line, the channel centre and the inner line
  arcLine(40, 40, 20, Math.PI, 1.5 * Math.PI, 1.0), arcLine(40, 40, 17, Math.PI, 1.5 * Math.PI, 0.45, ink ? "ink" : "accent"), arcLine(40, 40, 14, Math.PI, 1.5 * Math.PI, 0.45),
  ...(ink ? [strokes([deg(196), deg(254)].map((a) => [polar(40, 40, 13.2, a), polar(40, 40, 20.8, a)]), 0.6)] : []), // bar lines
  ...[deg(205), deg(225), deg(244)].map((a, i) => disc(...polar(40, 40, 17 + (i - 1) * 1.5, a), 1.25, "accent")),
  pen(curl(32.5, 32.5, 5.6, 1.3, deg(225), 1), 1.4, 141, ink ? "ink" : "accent", 0.8, 0), disc(32.5, 32.5, 0.9, "ink"),
  ...(ink ? [polyLine(curl(32.5, 32.5, 7.2, 1.0, deg(200), 1), 0.3, "ink")] : []),
]);

const band = (ink) => () => {
  const lines = stave(64, 548, 5, 2.2, 1.8, 3, 0.7, 70), out = lines.map((l) => line(l, 0.35, ink ? "ink" : "accent", 0, 0, 0.32));
  const r = rng(77), notes = [];
  for (let x = 84; x < 540; x += 26 + r() * 20) if (Math.abs(x - 306) > 30) notes.push([x, 5 + 2.2 * Math.sin(x / 70 + 0.7) + Math.floor(r() * 3) * 1.8 - 0.9]);
  out.push(dots(notes, 1.1, "accent", 0.45), disc(306, 8.5, 5.4, "paper"), pen(curl(306, 8.5, 4.6, 1.2, deg(200), 1), 0.9, 151, ink ? "ink" : "accent", 0.7, 0, 0.45));
  if (ink) out.push(strokes(notes.filter((_, i) => i % 3 === 0).map(([x, y]) => [[x + 1.1, y], [x + 1.1, y - 5]]), 0.3, "ink", 0.35));
  return out;
};

const sigil = (ink) => () => {
  const outer = Array.from({ length: 25 }, (_, i) => polar(50, 50, 33, deg(60 + i * 10))), inner = Array.from({ length: 25 }, (_, i) => polar(58.5, 43, 28.5, deg(300 - i * 9.6)));
  const cres = [...outer, ...inner];
  const prongs = [[43.4, 22], [43.4, 54], ...Array.from({ length: 9 }, (_, i) => polar(50, 54, 6.6, Math.PI - (Math.PI * (i + 1)) / 10)), [56.6, 54], [56.6, 22]];
  return [ringLine(50, 50, 45, 2.4), ringLine(50, 50, 40.6, 0.9), ...(ink ? [tickRing(50, 50, 41.6, 43.6, 36, 0.9)] : []),
    ...(ink ? [fillPoly(cres, "paper"), hatch(cres, 30, 2.4, 0.9, "mid"), polyLine(cres, 1, "ink", 1, true)] : [fillPoly(cres, "accent")]),
    polyLine(prongs, 3.2, "ink"), seg([[50, 60.6], [50, 80]], 3.4), disc(50, 82, 3, ink ? "ink" : "accent"), ringLine(50, 82, 3, 0.9),
    ...[1, 2].flatMap((k) => [arcLine(43.4, 26, 4 + k * 3.4, deg(140), deg(220), 0.9), arcLine(56.6, 26, 4 + k * 3.4, deg(-40), deg(40), 0.9)]),
    dots([[70, 66], [74, 58], [64, 73]], 1.6, ink ? "ink" : "accent")];
};

const mark = (ink) => () => [pen(curl(5, 5, 4, 1.2, deg(200), 1), 1.0, 161, ink ? "ink" : "accent", 0.7, 0), disc(5, 5, 1.1, "ink")];

const ornament = (ink) => () => {
  const ys = [8.2, 10, 11.8];
  return [...ys.map((y) => seg([[2.5, y], [19, y]], 0.5)), ...ys.map((y) => seg([[41, y], [57.5, y]], 0.5)),
    ...(ink ? [seg([[10, 7.4], [10, 12.6]], 0.5), seg([[50, 7.4], [50, 12.6]], 0.5)] : []),
    dots([[14, 8.2], [46, 11.8]], 1.1, "accent"),
    pen(curl(25, 10, 5.2, 1.1, 0, -1), 1.2, 171, "ink", 0.7, 0), pen(curl(35, 10, 5.2, 1.1, Math.PI, -1), 1.2, 172, "ink", 0.7, 0), disc(30, 10, 1.6, "accent")];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 26).map((s) => ({
  x: s.x, y: s.y, items: place([disc(0, s.k % 3 === 0 ? 0 : s.k % 3 === 1 ? -1.6 : 1.6, 0.95, "accent"), ...(ink && s.k % 4 === 0 ? [seg([[1, 0], [1, -4]], 0.3)] : [])], s.x, s.y, SIDE_ANGLE[s.side]),
}));

const background = (ink) => (W, H) => {
  // opaque lines and marks, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W * 11 + H);
  const groups = [[H * 0.2, 46, 0.4, 120, 7], [H * 0.47, 60, 2.1, 150, 8], [H * 0.74, 52, 4.0, 110, 7]];
  for (const [y0, amp, ph, k, gap] of groups) {
    const ls = stave(CLIP_IN - 10, W - CLIP_IN + 10, y0, amp, gap, 5, ph, k), ribbon = [...ls[0], ...ls[4].slice().reverse()];
    out.push(ink ? hatch(ribbon, 70, 3, 0.45, "mid") : fillPoly(ribbon, "wash", 0.38));
    const lift = ls[0].map(([x, y]) => [x, y - 26 - 8 * Math.sin(x / 60 + ph)]), halo = [...lift, ...ls[0].slice().reverse()];
    if (!ink) out.push(fillPoly(halo, "accent", 0.16));
    out.push(...ls.map((l, j) => line(l, j === 2 ? 0.8 : 0.5, A, 0, 0, 1)));
    const notes = [];
    for (let x = CLIP_IN + 10; x < W - CLIP_IN; x += 18 + r() * 34) { const j = Math.floor(r() * 9) / 2; notes.push([x, y0 + amp * Math.sin(x / k + ph) + j * gap - (j % 1 ? 0 : 0)]); }
    out.push(...notes.map(([x, y], i) => disc(x, y, i % 4 === 0 ? 3.6 : 2.6, A)), strokes(notes.filter((_, i) => i % 3 === 1).map(([x, y]) => [[x + 2.5, y], [x + 2.5, y - 20]]), 0.8, A));
  }
  // drifting notes between the staves and two great string curls
  out.push(dots(Array.from({ length: 50 }, () => [CLIP_IN + r() * (W - 2 * CLIP_IN), CLIP_IN + r() * (H - 2 * CLIP_IN)]), 1.5, A));
  out.push(pen(curl(W * 0.82, H * 0.33, 70, 1.4, deg(160), 1, 60), 6, 181, A, 0.85, 0), pen(curl(W * 0.16, H * 0.6, 54, 1.4, deg(-20), -1, 60), 5, 182, A, 0.85, 0));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage. Fine linen.
const texture = () => () => ({ w: 40, h: 40, items: [
  seg([[4, 6], [12, 6]], 0.3, "light", 0.3), seg([[22, 3], [22, 10]], 0.3, "light", 0.3), seg([[26, 28], [36, 28]], 0.3, "light", 0.3), seg([[9, 24], [9, 33]], 0.3, "light", 0.3),
  disc(33, 15, 0.4, "accent", 0.07),
] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
