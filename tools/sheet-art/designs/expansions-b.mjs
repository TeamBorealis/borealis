// Subclass expansions, part 2: Devotion, Hunter, Thief, Draconic, Fiend, Evoker. Each overrides only accent, sigil and ornament.
import { blob, disc, dots, ellipseLine, fillPoly, hatch, line, pen, polyLine, ray, ringLine, seg, star, strokes } from "./common.mjs";
import { deg, dottedRing, flame, flamePts, flank, polar, seal, solid } from "./expansion-kit.mjs";

const devotion = {
  key: "devotion", cls: "paladin", name: "Oath of Devotion", subclassNames: ["Oath of Devotion"], accent: "#4F6A8A",
  motif: "Lantern with a flame; oath ribbon",
  sigil: (ink) => {
    const glass = [[39, 31], [61, 31], [59, 63], [41, 63]];
    return [...seal(ink), ringLine(50, 19, 5, 1.4), fillPoly([[37, 31], [63, 31], [57, 24], [43, 24]], "ink"),
      fillPoly(glass, "paper"), ...(ink ? [hatch(glass, 90, 2.4, 0.85, "light")] : []), polyLine(glass, 1.6, "ink", 1, true), seg([[50, 31], [50, 40]], 0.9), seg([[50, 56], [50, 63]], 0.9),
      ...(ink ? [disc(50, 48, 7.6, "paper")] : []), flame(50, 57, 17, 5.4, "accent", 701, 0.8), blob(flamePts(50, 56, 8, 2.2, 0.3), 702, "paper", 0, 1, 0.05),
      fillPoly([[36, 63], [64, 63], [60, 70], [40, 70]], "ink"),
      strokes([[[31, 42], [25, 40]], [[31, 50], [24, 50]], [[69, 42], [75, 40]], [[69, 50], [76, 50]], [[32, 58], [26, 60]], [[68, 58], [74, 60]]], 1.2, ink ? "ink" : "accent")];
  },
  ornament: (ink) => {
    const band = [[17, 7], [24, 8.2], [30, 7.2], [36, 8.2], [43, 7], [43, 13], [36, 14.2], [30, 13.2], [24, 14.2], [17, 13]];
    const tailL = [[17, 7.6], [11, 7], [13.4, 10], [11, 13], [17, 12.4]], tailR = tailL.map(([x, y]) => [60 - x, y]);
    return [...flank(ink, 8, 52), ...solid(tailL, ink, { gap: 1.2, w: 0.5, outline: 0.6 }), ...solid(tailR, ink, { gap: 1.2, w: 0.5, outline: 0.6 }),
      fillPoly(band, "paper"), ...solid(band, ink, { angle: 90, gap: 1.4, w: 0.5, outline: 0.7 }), ...(ink ? [] : [polyLine(band, 0.6, "ink", 1, true)]),
      star(30, 10.2, 2.4, 0.8, ink ? "ink" : "paper")];
  },
};

const hunter = {
  key: "hunter", cls: "ranger", name: "Hunter", subclassNames: ["Hunter"], accent: "#76742A",
  motif: "Crossed arrows over a track; fletching",
  sigil: (ink) => {
    const arrow = (a) => {
      const c = Math.cos(a), s = Math.sin(a), P = (u, v) => [50 + u * c - v * s, 44 + u * s + v * c];
      const head = [P(-36, 0), P(-27, -5), P(-29, 0), P(-27, 5)], fl = [P(26, 0), P(33, -5.5), P(37, -5.5), P(31, 0), P(37, 5.5), P(33, 5.5)];
      return [seg([P(-29, 0), P(34, 0)], 1.6), ...solid(head, ink, { gap: 1.2, w: 0.85 }), ...solid(fl, ink, { angle: 0, gap: 1.6, w: 0.85, outline: 0.9 })];
    };
    const toes = [[41, 68], [47, 64.6], [53, 64.6], [59, 68]];
    return [...seal(ink), ...arrow(deg(-135)), ...arrow(deg(-45)),
      ...solid([[44, 79], [56, 79], [59, 74], [55, 70.4], [45, 70.4], [41, 74]], ink, { gap: 1.6 }), ...toes.map(([x, y]) => disc(x, y, 2.4, ink ? "ink" : "accent"))];
  },
  ornament: (ink) => {
    const vanes = [0, 4.2, 8.4].flatMap((d) => [[[38 + d, 10], [42 + d, 4.4]], [[38 + d, 10], [42 + d, 15.6]]]);
    return [...flank(ink, 8, 52), seg([[9, 10], [48, 10]], 0.8), strokes(vanes, 1, ink ? "ink" : "accent"), seg([[48, 7.6], [48, 12.4]], 0.8),
      fillPoly([[9, 10], [14, 7.4], [13, 10], [14, 12.6]], ink ? "ink" : "accent"), ...(ink ? [dots([[20, 10], [25, 10], [30, 10]], 0.6, "ink")] : [])];
  },
};

const thief = {
  key: "thief", cls: "rogue", name: "Thief", subclassNames: ["Thief"], accent: "#3E3E46",
  motif: "Grappling hook and coin; coiled rope",
  sigil: (ink) => [...seal(ink), line([[46, 16], [36, 18], [28, 26], [24, 36]], 1.2, "ink", 0, 0, 1, false),
    ringLine(48, 16, 3.8, 1.4), seg([[48, 20], [48, 60]], 2.6),
    pen([[48, 60], [40, 62], [33, 57], [31, 48]], 2.6, 801, "ink", 0.6, 0), pen([[48, 60], [56, 62], [63, 57], [65, 48]], 2.6, 802, "ink", 0.6, 0),
    fillPoly([[29, 50], [31, 43], [34, 49]], "ink"), fillPoly([[62, 49], [65, 43], [67, 50]], "ink"),
    pen([[48, 60], [43, 58], [41, 51]], 1.6, 803, "ink", 0.6, 0), pen([[48, 60], [53, 58], [55, 51]], 1.6, 804, "ink", 0.6, 0), // the two foreshortened prongs
    fillPoly([[39.6, 52], [41, 47], [42.8, 51.6]], "ink"), fillPoly([[53.2, 51.6], [55, 47], [56.4, 52]], "ink"),
    ...(ink ? [hatch(Array.from({ length: 24 }, (_, i) => polar(66, 70, 11, (i * Math.PI) / 12)), 45, 2.2, 0.9, "mid")] : [disc(66, 70, 11, "accent")]),
    ringLine(66, 70, 11, 1.1), ringLine(66, 70, 7.6, 0.9, ink ? "ink" : "paper"), star(66, 70, 4.4, 1.4, ink ? "ink" : "paper")],
  ornament: (ink) => [...flank(ink, 12, 48), ...[20, 25, 30, 35, 40].map((x) => ellipseLine(x, 10, 4.2, 6.6, deg(18), 0.8)),
    line([[12, 13], [15, 14.6], [17, 13.4]], 0.6), ...(ink ? [strokes([20, 25, 30, 35, 40].map((x) => [[x - 1.6, 4.6], [x + 1.6, 15.4]]), 0.5, "mid")] : []), disc(44.5, 6, 1, "accent")],
};

const draconic = {
  key: "draconic", cls: "sorcerer", name: "Draconic Sorcery", subclassNames: ["Draconic Sorcery", "Draconic Bloodline"], accent: "#2E7A5C",
  motif: "Scale and wing; scale pattern",
  sigil: (ink) => {
    const sh = [60, 30], tips = [[20, 26], [17, 44], [24, 60], [38, 70]];
    const scallop = (a, b, n = 6) => Array.from({ length: n }, (_, i) => { const t = (i + 1) / (n + 1), x = a[0] + (b[0] - a[0]) * t, y = a[1] + (b[1] - a[1]) * t; return [x + 3.4 * Math.sin(Math.PI * t), y - 1.2 * Math.sin(Math.PI * t)]; });
    const membrane = [sh, tips[0], ...scallop(tips[0], tips[1]), tips[1], ...scallop(tips[1], tips[2]), tips[2], ...scallop(tips[2], tips[3]), tips[3], [52, 52]];
    const scale = (x, y, r) => Array.from({ length: 13 }, (_, i) => polar(x, y, r, (Math.PI * i) / 12)); // half-round scale, flat edge up
    return [...seal(ink), ...solid(membrane, ink, { angle: 30, gap: 2.6 }), ...tips.map((t) => seg([sh, t], 1.4)), seg([sh, [52, 52]], 1.6), disc(sh[0], sh[1], 2.4, "ink"),
      ...[[64, 54, 7], [78, 54, 7], [71, 61, 7], [64, 68, 7], [78, 68, 7], [71, 75, 7]].flatMap(([x, y, r], i) => [fillPoly(scale(x, y, r), i % 2 && !ink ? "accent" : "paper"), polyLine(scale(x, y, r), 1.1, "ink", 1, true),
        ...(ink && i % 2 ? [hatch(scale(x, y, r), 45, 2, 0.85, "mid")] : [])])];
  },
  ornament: (ink) => {
    const sc = (x, y, r) => Array.from({ length: 11 }, (_, i) => polar(x, y, r, (Math.PI * i) / 10));
    const top = [20, 25, 30, 35, 40].map((x) => sc(x, 6.4, 2.6)), bot = [22.5, 27.5, 32.5, 37.5].map((x) => sc(x, 9.8, 2.6));
    return [...flank(ink, 15, 45), ...top.flatMap((p, i) => [fillPoly(p, i % 2 ? "paper" : ink ? "mid" : "accent"), polyLine(p, 0.5, "ink", 1, true)]),
      ...bot.flatMap((p, i) => [fillPoly(p, i % 2 ? "accent" : "paper"), polyLine(p, 0.5, "ink", 1, true)].map((it) => (ink && it.fill === "accent" ? { ...it, fill: "mid" } : it)))];
  },
};

const fiend = {
  key: "fiend", cls: "warlock", name: "Fiend Patron", subclassNames: ["Fiend Patron", "The Fiend"], accent: "#A8381E",
  motif: "Horned flame; ember",
  sigil: (ink) => [...seal(ink),
    pen([[40, 60], [30, 50], [26, 38], [30, 24]], 4.2, 901, "ink", 0.9, 0), pen([[60, 60], [70, 50], [74, 38], [70, 24]], 4.2, 902, "ink", 0.9, 0),
    ...(ink ? [blob(flamePts(50, 78, 50, 15, 2), 903, "paper", 0, 1, 0.05), hatch(flamePts(50, 78, 50, 15, 2), 70, 2.4, 0.9, "mid"), line(flamePts(50, 78, 50, 15, 2), 1.2, "ink", 0, 0, 1, true)]
      : [flame(50, 78, 50, 15, "accent", 903, 2)]),
    blob(flamePts(50, 76, 24, 6.5, 1), 904, "paper", 0, 1, 0.05), flame(50, 74, 12, 3.2, ink ? "ink" : "accent", 905, 0.6)],
  ornament: (ink) => [...flank(ink, 16, 44), flame(30, 15.5, 12.5, 3.6, ink ? "ink" : "accent", 911, 0.7), blob(flamePts(30, 15, 5.6, 1.5, 0.2), 912, "paper", 0, 1, 0.05),
    disc(23, 8, 0.9, "accent"), disc(37.5, 6.4, 0.8, "accent"), disc(20, 12.6, 0.6, "ink"), disc(40, 11.4, 0.6, "ink"), seg([[16, 15.8], [44, 15.8]], 0.6)],
};

const evoker = {
  key: "evoker", cls: "wizard", name: "Evoker", subclassNames: ["Evoker", "School of Evocation"], accent: "#B4532A",
  motif: "Lightning burst in a ring; spark",
  sigil: (ink) => [...seal(ink), ...(ink ? [dottedRing(36.5)] : []),
    ...Array.from({ length: 12 }, (_, i) => fillPoly(ray(50, 50, (i * Math.PI) / 6, 18.5, i % 2 ? 30 : 37, 0.12), ink ? "ink" : "accent")),
    disc(50, 50, 16, "paper"), ringLine(50, 50, 16, 1.4),
    ...solid([[54, 36], [42, 52], [50, 52], [46, 65], [59, 47], [51, 47]], ink, { angle: 60, gap: 1.8 })],
  ornament: (ink) => [...flank(ink, 13, 47), fillPoly([[33, 3], [25.5, 11], [30.5, 11], [27, 18], [35, 9], [30, 9]], ink ? "ink" : "accent"),
    disc(17, 10, 1.4, "accent"), disc(43, 10, 1.4, "accent"), ...(ink ? [ringLine(17, 10, 2.6, 0.5), ringLine(43, 10, 2.6, 0.5)] : [])],
};

export const expansions = [devotion, hunter, thief, draconic, fiend, evoker];
