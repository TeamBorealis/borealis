// General Borealis design (spec §9.1): today's art re-slotted (frame, corners, aurora ribbon as the band, divider
// star as the ornament, four-point heading star as the mark, the six ability sigils) plus three new slots in the
// same style: edge details (small stars and dots along the frame channel), a background of aurora curtains over a
// low horizon, and a texture of sparse paper fibres. Frame, corner, band and ornament come from colour.mjs / ink.mjs.
// Same rules as the class designs (art/README.md): soft fills carry alpha and are drawn first, lines and marks are
// opaque, nothing closer than 12 pt to the paper edge, background clipped at 30 pt.
import { CLIP_IN, blob, disc, dots, hatch, line, ringLine, rng, scatter, star, strokes } from "./common.mjs";

export const design = {
  key: "general", name: "Borealis", accent: "#B38000", wash: "#305754", maxOpacity: 0.24, inkMaxOpacity: 0.16,
  motif: "Aurora curtains over a low horizon, star-tick frame channel, paper fibres",
};

/** today's frame: outer line at 20 pt, inner at 25 pt; the channel between carries the edge details */
const CHANNEL = 22.5;
/** edge details start this far from each corner, clear of today's corner flourish (it reaches 74 pt) */
const EDGE_INSET = 84;

const spacedRun = (a, b, step) => {
  const n = Math.max(1, Math.round((b - a) / step));
  return Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n);
};

export const edges = (ink) => (W, H) => {
  const out = [];
  const item = (x, y, k) => (k % 2 === 0
    ? [star(x, y, 2.1, 0.65, "gold"), ...(ink ? [ringLine(x, y, 3.2, 0.3)] : [])]
    : [disc(x, y, 0.75, "gold"), ...(ink ? [dots([[x - 2, y], [x + 2, y]], 0.35, "ink")] : [])]);
  spacedRun(EDGE_INSET, W - EDGE_INSET, 30).forEach((x, k) => out.push({ x, y: CHANNEL, items: item(x, CHANNEL, k) }, { x, y: H - CHANNEL, items: item(x, H - CHANNEL, k) }));
  spacedRun(EDGE_INSET, H - EDGE_INSET, 30).forEach((y, k) => out.push({ x: CHANNEL, y, items: item(CHANNEL, y, k) }, { x: W - CHANNEL, y, items: item(W - CHANNEL, y, k) }));
  return out;
};

/** one aurora curtain: a wavy top edge, folds hanging down to a ragged hem */
const curtain = (r, x0, x1, top, drop, sway) => {
  const n = 26, topPts = [], hem = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n, x = x0 + (x1 - x0) * t;
    topPts.push([x + sway * Math.sin(t * 3.1), top + 26 * Math.sin(t * 5.3 + x0 / 90) + 10 * Math.sin(t * 13)]);
    hem.push([x + sway * Math.sin(t * 3.1 + 0.8), top + drop * (0.72 + 0.28 * Math.sin(t * 4.2 + x1 / 70)) + 12 * (r() - 0.5)]);
  }
  return { topPts, hem, poly: [...topPts, ...hem.reverse()] };
};

export const background = (ink) => (W, H) => {
  const r = rng(W * 11 + H), out = [], L = ink ? "ink" : "wash", G = ink ? "mid" : "gold";
  const curtains = [
    curtain(r, W * 0.04, W * 0.58, H * 0.1, H * 0.46, 34),
    curtain(r, W * 0.38, W * 0.97, H * 0.06, H * 0.38, -28),
    curtain(r, W * 0.18, W * 0.82, H * 0.3, H * 0.34, 22),
  ];
  // horizon: two low ridges along the bottom
  const ridge = (base, amp, ph) => Array.from({ length: 33 }, (_, i) => { const x = CLIP_IN + ((W - 2 * CLIP_IN) * i) / 32; return [x, base - amp * (0.5 + 0.5 * Math.sin(i / 3.1 + ph)) - amp * 0.4 * Math.sin(i / 1.7 + ph * 2)]; });
  const far = ridge(H * 0.9, 34, 0.4), near = ridge(H * 0.95, 22, 2.2);
  const area = (pts) => [...pts, [W - CLIP_IN, H - CLIP_IN], [CLIP_IN, H - CLIP_IN]];
  // soft fills first (they carry the alpha)
  if (ink) {
    curtains.forEach((c, k) => out.push(hatch(c.poly, 90 + (k - 1) * 8, 3.2, 0.4, "mid")));
    out.push(hatch(area(far), 30, 3.4, 0.4, "mid"), hatch(area(near), -30, 2.6, 0.4, "mid"));
  } else {
    curtains.forEach((c, k) => {
      out.push(blob(c.poly, 401 + k, "wash", 2, [0.42, 0.34, 0.3][k]));
      const fringe = [...c.hem.slice().reverse().map(([x, y]) => [x, y - 30]), ...c.hem];
      out.push(blob(fringe, 411 + k, "gold", 1.5, 0.32));
    });
    out.push(blob(area(far), 421, "wash", 1, 0.4), blob(area(near), 422, "wash", 1, 0.62));
  }
  // folds: opaque hairlines hanging from each curtain's top edge
  curtains.forEach((c) => {
    for (let i = 1; i < c.topPts.length - 1; i += 1) {
      const [x, y] = c.topPts[i], len = 60 + r() * 150, lean = (r() - 0.5) * 18;
      out.push(line([[x, y], [x + lean * 0.4, y + len * 0.5], [x + lean, y + len]], i % 3 === 0 ? 0.7 : 0.4, i % 4 === 0 ? G : L, 500 + i, 0.4));
    }
    out.push(line(c.topPts, 0.9, L, 600, 0.3));
  });
  out.push(line(far, 0.8, L, 610, 0.2), line(near, 1.0, L, 611, 0.2));
  // stars above the curtains and a few in the gaps
  const field = scatter(r, 150, CLIP_IN, CLIP_IN, W - CLIP_IN, H * 0.82);
  out.push(dots(field.filter((_, k) => k % 3 === 0), 0.9, G), dots(field.filter((_, k) => k % 3 === 1), 0.6, L), dots(field.filter((_, k) => k % 3 === 2), 0.4, G));
  [[0.12, 0.08], [0.86, 0.22], [0.64, 0.05], [0.3, 0.6], [0.9, 0.7]].forEach(([fx, fy], k) => out.push(star(W * fx, H * fy, 4 + (k % 2) * 2, 1, G)));
  // strokes of light between the curtains
  out.push(strokes(Array.from({ length: 16 }, (_, i) => { const x = W * (0.08 + 0.055 * i), y = H * (0.5 + 0.04 * Math.sin(i * 1.3)); return [[x, y], [x + 4, y + 22 + 10 * Math.sin(i)]]; }), 0.4, G));
  return out;
};

/** paper fibres: a few short faint hairlines on a large tile (S14: never a tone); colour only */
export const texture = () => () => ({
  w: 48, h: 48,
  items: [
    line([[6, 8], [10, 9.5], [14, 9]], 0.3, "wash", 701, 0, 0.08),
    line([[30, 26], [33, 29], [34, 33]], 0.3, "mid", 702, 0, 0.06),
    line([[18, 40], [23, 39], [26, 41]], 0.3, "gold", 703, 0, 0.07),
  ],
});
