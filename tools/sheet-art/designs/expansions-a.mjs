// Subclass expansions, part 1: Berserker, Lore, Life, Land, Champion, Open Hand. Each overrides only accent, sigil and ornament.
import { arcLine, blob, disc, fillPoly, hatch, line, pen, place, polyLine, ray, ringLine, seg, strokes } from "./common.mjs";
import { capsule, deg, flame, flank, leafPts, polar, seal, solid } from "./expansion-kit.mjs";

const berserker = {
  key: "berserker", cls: "barbarian", name: "Path of the Berserker", subclassNames: ["Path of the Berserker"], accent: "#9E2A2B",
  motif: "Flame-edged axe head; torn-edge flourish",
  sigil: (ink) => {
    const edge = Array.from({ length: 13 }, (_, i) => polar(48, 40, 22, deg(-58 + (116 * i) / 12)));
    const head = [[44, 31], [54, 28], ...edge, [54, 52], [44, 49]];
    return [...seal(ink), seg([[42, 84], [42, 17]], 3.4), ...solid(head, ink, { angle: 60 }), ...(ink ? [] : [polyLine(head, 1.2, "ink", 1, true)]),
      ...[-42, -14, 14, 42].map((d, i) => { const [x, y] = polar(48, 40, 21, deg(d)); // flame tongues licking off the edge
        return place([flame(0, 0, 9 + (i % 2) * 2, 2.6, ink ? "ink" : "accent", 300 + i, 0.6)], x, y, deg(d) + Math.PI / 2)[0]; }),
      disc(42, 17, 2.4, "ink"), seg([[38, 70], [46, 70]], 1.6), seg([[38, 75], [46, 75]], 1.6)];
  },
  ornament: (ink) => {
    const top = Array.from({ length: 13 }, (_, i) => [14 + i * 2.67, 6.6 + (i % 2 ? 1.6 : 0) + (i % 3 === 0 ? -0.6 : 0)]);
    const bot = Array.from({ length: 13 }, (_, i) => [46 - i * 2.67, 13.4 - (i % 2 ? 1.4 : 0) + (i % 4 === 1 ? 0.7 : 0)]);
    return [...flank(ink, 11, 49), ...solid([...top, ...bot], ink, { angle: 60, gap: 1.6, w: 0.5, outline: 0.6 }), disc(10, 10, 1.1, "accent"), disc(50, 10, 1.1, "accent")];
  },
};

const lore = {
  key: "lore", cls: "bard", name: "College of Lore", subclassNames: ["College of Lore"], accent: "#1F6670",
  motif: "Open book with a quill; quill nib",
  sigil: (ink) => {
    const left = [[16, 34], [30, 31], [49, 36], [49, 68], [30, 63], [16, 66]], right = left.map(([x, y]) => [100 - x - 2, y]);
    const rows = (x0, x1) => Array.from({ length: 5 }, (_, i) => [[x0, 41 + i * 5], [x1, 40 + i * 5 - (x0 < 50 ? -1 : 1) * 0.6]]);
    const vane = [[60, 66], [64, 50], [74, 34], [84, 18], [80, 36], [70, 54], [62, 66]];
    return [...seal(ink), fillPoly(left, "paper"), fillPoly(right, "paper"), polyLine(left, 1.6, "ink", 1, true), polyLine(right, 1.6, "ink", 1, true),
      strokes([...rows(21, 45), ...(ink ? rows(53, 77) : rows(53, 66))], 0.9, ink ? "mid" : "ink"),
      ...solid(vane, ink, { angle: 30, gap: 2, w: 0.85, outline: 1 }), seg([[58, 74], [84, 18]], 1.4), seg([[16, 70], [82, 70]], 1.2)];
  },
  ornament: (ink) => {
    const nib = [[30, 2], [35.5, 8], [32.4, 15.6], [30, 18.4], [27.6, 15.6], [24.5, 8]];
    return [...flank(ink, 12, 48), line([[12, 10], [18, 8.6], [22, 10]], 0.6), line([[48, 10], [42, 8.6], [38, 10]], 0.6),
      ...solid(nib, ink, { angle: 90, gap: 1.2, w: 0.5, outline: 0.7 }), ...(ink ? [] : [polyLine(nib, 0.6, "ink", 1, true)]),
      seg([[30, 9.6], [30, 17]], 0.6, ink ? "ink" : "paper"), disc(30, 8.6, 1.3, "paper"), ringLine(30, 8.6, 1.3, 0.5)];
  },
};

const life = {
  key: "life", cls: "cleric", name: "Life Domain", subclassNames: ["Life Domain"], accent: "#4F7A2E",
  motif: "Sprouting sun; laurel sprig",
  sigil: (ink) => [...seal(ink),
    ...Array.from({ length: 12 }, (_, i) => deg(i * 30 + 15)).filter((a) => Math.abs(a - deg(270)) > deg(40))
      .map((a, i) => fillPoly(ray(50, 62, a, 15, i % 2 ? 22 : 27, 0.1), ink ? "ink" : "accent")),
    disc(50, 62, 11.5, ink ? "paper" : "accent"), ...(ink ? [hatch(Array.from({ length: 20 }, (_, i) => polar(50, 62, 11.5, (i * Math.PI) / 10)), 45, 2.2, 0.9, "mid"), ringLine(50, 62, 11.5, 1.2)] : []),
    pen([[50, 52], [50, 40], [51, 24]], 2.4, 401, "ink", 0.4, 0.2),
    ...solid(leafPts(50, 38, 17, 5.2, deg(205)), ink, { angle: 20 }), ...solid(leafPts(50.6, 31, 17, 5.2, deg(-30)), ink, { angle: -30 }),
    ...(ink ? [] : [seg([[50, 38], [35.5, 31.4]], 0.85, "paper"), seg([[50.6, 31], [65.3, 22.5]], 0.85, "paper")])],
  ornament: (ink) => [...flank(ink, 12, 48), line([[12, 11], [30, 9.6], [48, 11]], 0.8),
    ...[16, 22, 28, 34, 40].flatMap((x) => [...solid(leafPts(x, 10.2, 5.6, 1.8, deg(-150)), ink, { gap: 1, w: 0.5, outline: 0.5 }),
      ...solid(leafPts(x + 2.4, 10.6, 5.6, 1.8, deg(150)), ink, { gap: 1, w: 0.5, outline: 0.5 })]),
    disc(46, 9, 1.3, "accent")],
};

const land = {
  key: "land", cls: "druid", name: "Circle of the Land", subclassNames: ["Circle of the Land"], accent: "#7A5530",
  motif: "Three-ring landscape; standing stones",
  sigil: (ink) => {
    const half = (r) => Array.from({ length: 21 }, (_, i) => polar(50, 58, r, Math.PI + (Math.PI * i) / 20));
    return [...seal(ink), ...(ink ? [hatch([...half(30), [80, 58], [20, 58]], 90, 2.6, 0.9, "mid")] : [fillPoly(half(30), "accent")]),
      fillPoly(half(22), "paper"), ...solid(half(14), ink, { angle: 0, gap: 2 }), disc(50, 52, 3.4, ink ? "ink" : "paper"),
      arcLine(50, 58, 30, Math.PI, 2 * Math.PI, 1.6), arcLine(50, 58, 22, Math.PI, 2 * Math.PI, 1.2), arcLine(50, 58, 14, Math.PI, 2 * Math.PI, 1),
      seg([[14, 58], [86, 58]], 1.8), line([[20, 66], [32, 64], [46, 67], [60, 64], [80, 66]], 1.3), line([[26, 73], [40, 71], [56, 74], [74, 72]], 1.1), line([[34, 80], [50, 78], [66, 80]], 0.9)];
  },
  ornament: (ink) => {
    const stone = (x, w, h) => [[x - w / 2, 16], [x - w / 2 + 0.3, 16 - h + 1], [x - w / 4, 16 - h], [x + w / 4, 16 - h], [x + w / 2 - 0.3, 16 - h + 1], [x + w / 2, 16]];
    return [...flank(ink, 13, 47), seg([[13, 16.4], [47, 16.4]], 0.6), ...[[16, 3, 6], [22, 3.4, 9], [38, 3.4, 9], [44, 3, 6]].flatMap(([x, w, h]) => solid(stone(x, w, h), ink, { gap: 1, w: 0.5, outline: 0.5 })),
      ...solid(stone(27, 3.4, 12), ink, { gap: 1, w: 0.5, outline: 0.5 }), ...solid(stone(33, 3.4, 12), ink, { gap: 1, w: 0.5, outline: 0.5 }),
      ...solid([[24.6, 4], [35.4, 4], [35.4, 6], [24.6, 6]], ink, { gap: 1, w: 0.5, outline: 0.5 })];
  },
};

const champion = {
  key: "champion", cls: "fighter", name: "Champion", subclassNames: ["Champion"], accent: "#8A6A2A",
  motif: "Laurel-crowned blade; small crown",
  sigil: (ink) => {
    const blade = [[50, 10], [54, 18], [54, 64], [46, 64], [46, 18]];
    const leaves = (side) => Array.from({ length: 6 }, (_, i) => { const a = deg(side > 0 ? -20 + i * 24 : 200 - i * 24), p = polar(50, 42, 22, a);
      return leafPts(p[0], p[1], 9, 2.8, a + side * deg(-70)); });
    return [...seal(ink), arcLine(50, 42, 22, deg(-28), deg(100), 1.3), arcLine(50, 42, 22, deg(80), deg(208), 1.3),
      ...[...leaves(1), ...leaves(-1)].flatMap((l) => solid(l, ink, { gap: 1.4, w: 0.85, outline: 0.9 })),
      fillPoly(blade, "paper"), polyLine(blade, 1.3, "ink", 1, true), seg([[50, 20], [50, 60]], 0.9),
      fillPoly([[34, 64], [66, 64], [63, 69], [37, 69]], "ink"), fillPoly([[47.5, 69], [52.5, 69], [52.5, 80], [47.5, 80]], "ink"),
      disc(50, 84, 3.6, ink ? "ink" : "accent"), ringLine(50, 84, 3.6, 0.9)];
  },
  ornament: (ink) => {
    const crown = [[21, 15], [21, 9], [24.5, 12], [27, 5], [30, 10], [33, 5], [35.5, 12], [39, 9], [39, 15]];
    return [...flank(ink, 15, 45), ...solid(crown, ink, { angle: 90, gap: 1.2, w: 0.5, outline: 0.7 }), ...(ink ? [] : [polyLine(crown, 0.6, "ink", 1, true)]),
      seg([[21, 15.8], [39, 15.8]], 0.8), disc(27, 4.6, 1, "accent"), disc(33, 4.6, 1, "accent"), disc(21, 8.4, 0.8, "ink"), disc(39, 8.4, 0.8, "ink")];
  },
};

const openHand = {
  key: "openhand", cls: "monk", name: "Warrior of the Open Hand", subclassNames: ["Warrior of the Open Hand", "Way of the Open Hand"], accent: "#2C4A72",
  motif: "Open palm inside a brush circle; wave crest",
  sigil: (ink) => {
    const fingers = [[[41, 48], [40, 29], 3.3], [[47, 46], [47.5, 24], 3.4], [[53, 46], [54.5, 25], 3.4], [[59, 49], [61, 31], 3.1]];
    const palm = [[38, 46], [62, 46], [63, 62], [58, 72], [44, 72], [38, 62]];
    const parts = [blob(palm, 501, ink ? "paper" : "accent", 0, 1, 0.05), ...fingers.map(([p, q, r]) => fillPoly(capsule(p, q, r), ink ? "paper" : "accent")),
      fillPoly(capsule([40, 60], [29, 50], 3.3), ink ? "paper" : "accent")];
    const outline = ink ? [...fingers.map(([p, q, r]) => polyLine(capsule(p, q, r), 0.9, "ink", 1, true)), polyLine(capsule([40, 60], [29, 50], 3.3), 0.9, "ink", 1, true), line(palm, 1, "ink", 0, 0, 1, true),
      hatch(palm, 45, 2.4, 0.9, "mid")] : [];
    const brush = Array.from({ length: 30 }, (_, i) => polar(50, 50, 36 + Math.sin(i / 4) * 0.8, deg(-60 + i * 11)));
    return [...seal(ink), pen(brush, 4.6, 502, "ink", 0.85, 0.3), ...parts, ...outline, disc(50, 60, 2.6, ink ? "ink" : "paper")];
  },
  ornament: (ink) => {
    const crest = [[13, 14], [19, 13.4], [24, 11], [27, 6.5], [31.5, 4.2], [35.5, 5.6], [36.5, 8.6], [34, 10.2], [31.6, 8.6]];
    return [...flank(ink, 11, 49), pen(crest, 2.2, 601, ink ? "ink" : "accent", 0.7, 0.05), line([[30, 13.6], [38, 13], [47, 14]], 0.8),
      ...(ink ? [line([[15, 16.2], [26, 15.4], [38, 16], [46, 15.6]], 0.5)] : []), disc(41, 9, 0.9, "accent"), disc(44, 6.6, 0.7, "accent")];
  },
};

export const expansions = [berserker, lore, life, land, champion, openHand];
