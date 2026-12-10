// Fighter: forged steel. A riveted plate border with strap clamps, bracket-plate corners, a chevron strip
// over the header, a heater shield pierced by an upright blade as the sigil, and large chevrons, a shield
// and crossed blades behind the sheet. Heraldic in spirit, drawn from generic shapes only.
import {
  CLIP_IN, FRAME_IN, FRAME_OUT, disc, dots, edgeSlots, fillPoly, hatch, insetPoly, line, midSides, place, polyLine,
  ringLine, rng, seg, sideRuns, strokes, toCorner,
} from "./common.mjs";

export const design = {
  key: "fighter", name: "Fighter", accent: "#4A5F73", wash: "#6E5A3E", maxOpacity: 0.27, inkMaxOpacity: 0.16,
  match: { classNames: ["Fighter"] },
  motif: "Riveted plate border, strap clamps, bracket corners, chevrons",
};

/** heater shield outline: flat top with slight shoulders, sides that sweep to a point */
export const shieldPts = (cx, top, hw, h) => {
  const side = Array.from({ length: 21 }, (_, i) => { const t = i / 20; return [cx + hw * (1 - Math.pow(t, 2.4)), top + 0.04 * h + 0.96 * h * t]; });
  return [[cx - hw, top + 0.04 * h], [cx - hw * 0.5, top + 0.005 * h], [cx, top], [cx + hw * 0.5, top + 0.005 * h], ...side, ...side.slice(0, -1).reverse().map(([x, y]) => [2 * cx - x, y])];
};
/** rivet: steel disc, ink ring, a paper glint */
const rivet = (x, y, r, ink, ringW = 0.35) => [disc(x, y, r, "accent"), ringLine(x, y, r, ringW), disc(x - r * 0.35, y - r * 0.35, r * 0.3, "paper", ink ? 1 : 0.85)];
/** sword pointing up, crossing point at the origin (blade -len..0, guard, grip, pommel below); opaque lines, soft blade */
const sword = (len, hw, tone, ink) => {
  const blade = [[0, -len], [hw, -len + hw * 4], [hw, 0], [-hw, 0], [-hw, -len + hw * 4]];
  const guard = [[-hw * 4.2, 0], [hw * 4.2, 0], [hw * 3.6, hw * 1.2], [-hw * 3.6, hw * 1.2]];
  const grip = [[-hw * 0.65, hw * 1.2], [hw * 0.65, hw * 1.2], [hw * 0.65, hw * 6], [-hw * 0.65, hw * 6]];
  return [
    ink ? hatch(blade, 90, 2.6, 0.5, "mid") : fillPoly(blade, "wash", 0.65), polyLine(blade, 0.7, tone, 1, true), seg([[0, -len + hw * 6], [0, -hw * 2]], 0.45, tone),
    ink ? polyLine(guard, 0.6, tone, 1, true) : fillPoly(guard, tone), ink ? polyLine(grip, 0.6, tone, 1, true) : fillPoly(grip, tone),
    ringLine(0, hw * 7.2, hw * 1.15, 0.7, tone),
  ];
};

const frame = (ink) => (W, H) => {
  const out = [];
  sideRuns(W, H, FRAME_OUT, 57).forEach((r, i) => out.push(line(r, 1.6, "ink", 31 + i, 0.18)));
  sideRuns(W, H, FRAME_OUT + 1.9, 57).forEach((r) => out.push(seg(r, 0.3, "ink")));
  sideRuns(W, H, FRAME_IN, 57).forEach((r, i) => out.push(line(r, 0.5, "ink", 41 + i, 0.15)));
  if (ink) for (const [[x0, y0], [x1, y1]] of sideRuns(W, H, 0, 59)) { // engraved plate: diagonal hatching in the channel
    const horiz = y0 === y1, a = horiz ? (y0 === 0 ? FRAME_OUT + 2.3 : H - FRAME_IN) : (x0 === 0 ? FRAME_OUT + 2.3 : W - FRAME_IN), b = a + FRAME_IN - FRAME_OUT - 2.3;
    const poly = horiz ? [[x0, a], [x1, a], [x1, b], [x0, b]] : [[a, y0], [b, y0], [b, y1], [a, y1]];
    out.push(hatch(poly, 45, 2.2, 0.3, "ink"));
  }
  for (const [x, y, a] of midSides(W, H)) { // strap clamp with two rivets
    const plate = [[-9, -4.8], [9, -4.8], [9, 4.8], [-9, 4.8]];
    out.push(...place([fillPoly(plate, "paper"), ...(ink ? [hatch(plate, -45, 1.5, 0.3, "mid")] : []), polyLine(plate, 0.6, "ink", 1, true),
      ...(ink ? [disc(-4.6, 0, 2, "paper"), disc(4.6, 0, 2, "paper")] : []), ...rivet(-4.6, 0, 1.3, ink, 0.3), ...rivet(4.6, 0, 1.3, ink, 0.3)], x, y, a));
  }
  return out;
};

const corner = (ink) => () => {
  const plate = [[14, 24], [24, 14], [60, 14], [56, 31], [31, 31], [31, 56], [14, 60]];
  return toCorner([
    fillPoly(plate, "paper"), ...(ink ? [hatch(plate, 45, 1.7, 0.3, "mid")] : []), polyLine(plate, 1.1, "ink", 1, true),
    polyLine(insetPoly(plate, -2.6), 0.35, "ink", 1, true),
    polyLine([[35, 54], [35, 35], [54, 35]], 0.9, ink ? "ink" : "accent"), polyLine([[37.6, 49], [37.6, 37.6], [49, 37.6]], 0.35, "ink"),
    ...(ink ? [disc(21.5, 21.5, 3.3, "paper"), disc(44, 22.5, 2.5, "paper"), disc(22.5, 44, 2.5, "paper")] : []),
    ...rivet(21.5, 21.5, 2.4, ink, 0.4), ...rivet(44, 22.5, 1.6, ink), ...rivet(22.5, 44, 1.6, ink),
  ]);
};

const band = (ink) => () => {
  const xs = []; for (let x = 76; x <= 536; x += 14) if (Math.abs(x - 306) > 18) xs.push(x);
  const chev = (x, dy, w) => polyLine([[x - 4.5, 5.5 + dy], [x, 10 + dy], [x + 4.5, 5.5 + dy]], w, ink ? "ink" : "accent", 0.42);
  const plate = [[294, 8], [306, 3.4], [318, 8], [306, 12.6]];
  return [
    seg([[64, 3.4], [286, 3.4]], 0.35, "ink"), seg([[326, 3.4], [548, 3.4]], 0.35, "ink"), seg([[64, 12.6], [286, 12.6]], 0.35, "ink"), seg([[326, 12.6], [548, 12.6]], 0.35, "ink"),
    ...xs.map((x) => chev(x, -1, 0.8)), ...(ink ? xs.map((x) => chev(x, 1.6, 0.3)) : []),
    polyLine(plate, 0.5, "ink", 0.5, true), disc(306, 8, 1.6, "accent", 0.5), disc(60, 8, 1.3, "accent", 0.5), disc(552, 8, 1.3, "accent", 0.5),
  ].map((it) => (it.stroke === "ink" && it.alpha === 1 ? { ...it, alpha: 0.35 } : it));
};

const sigil = (ink) => () => {
  const shield = shieldPts(50, 14, 34, 78), inner = shieldPts(50, 19.5, 28.5, 66);
  const chevron = [[28, 64], [50, 48], [72, 64], [68.4, 71], [50, 57.5], [31.6, 71]];
  const blade = [[50, 4], [54.4, 13], [54.4, 66], [45.6, 66], [45.6, 13]];
  return [
    ...(ink ? [hatch(inner, 0, 2.6, 0.9, "mid")] : []),
    polyLine(shield, 3, "ink", 1, true), polyLine(inner, 1.1, ink ? "ink" : "accent", 1, true),
    fillPoly(chevron, "accent"),
    fillPoly(blade, "paper"), polyLine(blade, 1.3, "ink", 1, true), seg([[50, 15], [50, 62]], 0.9),
    fillPoly([[33, 66], [67, 66], [64, 71.5], [36, 71.5]], "ink"), fillPoly([[47.4, 71.5], [52.6, 71.5], [52.6, 83], [47.4, 83]], "ink"),
    strokes([[[47.4, 75], [52.6, 75]], [[47.4, 79], [52.6, 79]]], 0.9, "paper"),
    disc(50, 87.5, 3.8, "accent"), ringLine(50, 87.5, 3.8, 0.9),
    ...(ink ? [disc(24.5, 23, 3.6, "paper"), disc(75.5, 23, 3.6, "paper")] : []),
    ...rivet(24.5, 23, 2.6, ink, 0.9), ...rivet(75.5, 23, 2.6, ink, 0.9),
  ];
};

const mark = (ink) => () => {
  const d = [[3.6, 1.8], [6.8, 5], [3.6, 8.2], [0.4, 5]];
  return [fillPoly(d, "paper"), polyLine(d, 0.55, "ink", 1, true), disc(3.6, 5, ink ? 1.2 : 1, "accent"), polyLine([[7.4, 2.6], [9.4, 5], [7.4, 7.4]], 0.8, ink ? "ink" : "accent")];
};

const ornament = (ink) => () => {
  const plate = [[30, 2.5], [38.5, 10], [30, 17.5], [21.5, 10]];
  return [
    seg([[2.5, 10], [6, 10]], 0.8), seg([[54, 10], [57.5, 10]], 0.8), disc(9, 10, 1.2, "accent"), disc(51, 10, 1.2, "accent"),
    polyLine([[17.5, 5.5], [13, 10], [17.5, 14.5]], 0.9), polyLine([[42.5, 5.5], [47, 10], [42.5, 14.5]], 0.9),
    fillPoly(plate, "paper"), ...(ink ? [hatch(plate, 45, 1.4, 0.5, "mid")] : []), polyLine(plate, 0.9, "ink", 1, true),
    polyLine(plate.map(([x, y]) => [30 + (x - 30) * 0.66, 10 + (y - 10) * 0.66]), 0.5, "ink", 1, true),
    ...(ink ? [disc(30, 10, 2.9, "paper")] : []), ...rivet(30, 10, 2.1, ink, 0.6),
  ];
};

const edges = (ink) => (W, H) => edgeSlots(W, H, 24, 64, 16).map((s) => ({ x: s.x, y: s.y, items: place([disc(0, 0, 1.5, "accent"), disc(-0.5, -0.5, 0.45, "paper", ink ? 1 : 0.85)], s.x, s.y) })); // ringless rivet: half the paths

const background = (ink) => (W, H) => {
  // opaque lines, soft fills drawn first (see wizard.mjs for the rule)
  const out = [], A = ink ? "ink" : "accent", r = rng(W + H), cx = W / 2, cy = H * 0.45;
  const span = cx - CLIP_IN, slope = 0.55;
  const chevs = [[H * 0.6, 24], [H * 0.6 + 40, 8], [H * 0.6 + 62, 24]].map(([ya, t]) =>
    [[CLIP_IN, ya + span * slope], [cx, ya], [W - CLIP_IN, ya + span * slope], [W - CLIP_IN, ya + span * slope + t], [cx, ya + t], [CLIP_IN, ya + span * slope + t]]);
  for (const p of chevs) out.push(ink ? hatch(p, -30, 2.4, 0.5, "mid") : fillPoly(p, "wash", 0.75), polyLine(p, 0.7, A, 1, true));
  // crossed blades behind a great shield (the shield knocks them out with paper)
  for (const a of [-0.6, 0.6]) out.push(...place(sword(300, 11, A, ink), cx, cy, a));
  const shield = shieldPts(cx, cy - 175, 150, 370), inner = shieldPts(cx, cy - 160, 134, 340);
  const chev = [[cx - 112, cy + 62], [cx, cy - 8], [cx + 112, cy + 62], [cx + 104, cy + 92], [cx, cy + 24], [cx - 104, cy + 92]];
  out.push(fillPoly(shield, "paper"), ink ? hatch(inner, 0, 3, 0.5, "mid") : fillPoly(inner, "wash", 0.38), ink ? hatch(chev, 45, 2.2, 0.5, "ink") : fillPoly(chev, "accent", 0.75));
  out.push(polyLine(shield, 3, A, 1, true), polyLine(inner, 0.9, A, 1, true), polyLine(chev, 0.6, A, 1, true));
  const rim = []; for (let i = 2; i < inner.length - 2; i += 2) rim.push(inner[i]);
  out.push(dots(rim, 2, A));
  // hammer marks: small dents scattered on the field
  out.push(dots(Array.from({ length: 70 }, () => [CLIP_IN + r() * (W - 2 * CLIP_IN), CLIP_IN + r() * (H - 2 * CLIP_IN)]), 0.7, A));
  return out;
};

// Texture = sparse, faint marks on a large tile (S14: never a tone over the page); counted in coverage.
const texture = () => () => ({ w: 60, h: 24, items: [seg([[4, 5], [20, 5]], 0.3, "ink", 0.06), seg([[32, 17], [52, 17]], 0.3, "accent", 0.07)] });

export const draw = (ink) => ({
  frame: frame(ink), corner: corner(ink), band: band(ink), sigil: sigil(ink), mark: mark(ink), ornament: ornament(ink),
  edges: edges(ink), background: background(ink), texture: texture(ink),
});
