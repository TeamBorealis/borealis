import { classOf, rawWords, saidWords, sameAs, slips, stem, tokensOf } from "./words";

/** One thing the search can find: its name, the words players use for it, and the rest of what it says. */
export interface SearchDoc {
  id: string;
  title: string;
  phrases: readonly string[];
  body: string;
}

export interface Hit {
  id: string;
  score: number;
}

/** How much each part of a place counts (tuned on test searches kept apart from the phrases: `finder-quality.test.ts`). */
export interface Weights {
  title: number; phrase: number; body: number;
  /** A word of the same class (any skill) and a word that means the same, against the word itself. */
  classWord: number; sameWord: number; typo: number; prefix: number;
  /** The best single phrase against all the words together. */
  bestPhrase: number;
  /** Every typed word starts a word of the name. */
  nameMatch: number;
}

export const WEIGHTS: Weights = { title: 8, phrase: 1, body: 0.5, classWord: 0.7, sameWord: 0.6, typo: 0.8, prefix: 0.7, bestPhrase: 1.5, nameMatch: 1.4 };

const K1 = 1.2;
const B = 0.6;
/** A result says at least this share of what was typed, and is at least this close to the best one. */
const MIN_COVERAGE = 0.3;
const MIN_OF_BEST = 0.5;

interface Entry {
  doc: SearchDoc;
  tf: ReadonlyMap<string, number>;
  length: number;
  phrases: readonly ReadonlyMap<string, number>[];
  nameWords: readonly string[];
}

export interface Index {
  entries: readonly Entry[];
  idf: ReadonlyMap<string, number>;
  mean: number;
  weights: Weights;
}

/** A text's tokens with their classes: "nature" also counts as a skill, at the class word's weight. */
function weighted(text: string, classWord: number): Map<string, number> {
  const out = new Map<string, number>();
  const put = (t: string, w: number) => out.set(t, Math.max(out.get(t) ?? 0, w));
  for (const t of tokensOf(text)) {
    put(t, 1);
    const c = classOf(t);
    if (c) put(c, classWord);
  }
  return out;
}

export function buildIndex(docs: readonly SearchDoc[], weights: Weights = WEIGHTS): Index {
  const entries = docs.map((doc): Entry => {
    const tf = new Map<string, number>();
    const count = (text: string, by: number) => weighted(text, weights.classWord).forEach((w, t) => tf.set(t, (tf.get(t) ?? 0) + w * by));
    count(doc.title, weights.title);
    doc.phrases.forEach((p) => count(p, weights.phrase));
    count(doc.body, weights.body);
    const phrases = [doc.title, ...doc.phrases].map((p) => weighted(p, weights.classWord));
    return { doc, tf, length: [...tf.values()].reduce((a, b) => a + b, 0), phrases, nameWords: rawWords(doc.title) };
  });
  const df = new Map<string, number>();
  entries.forEach((e) => e.tf.forEach((_, t) => df.set(t, (df.get(t) ?? 0) + 1)));
  const idf = new Map([...df].map(([t, n]) => [t, Math.log(1 + (entries.length - n + 0.5) / (n + 0.5))]));
  return { entries, idf, mean: entries.reduce((a, e) => a + e.length, 0) / Math.max(1, entries.length), weights };
}

/** What a typed word may stand for in the index, each with its weight: itself, a longer word it starts, its corrected
 * spelling, the words that mean the same and its class. */
function readings(index: Index, token: string, typing: boolean): ReadonlyMap<string, number> {
  const w = index.weights;
  const out = new Map<string, number>();
  const put = (t: string, by: number) => { if (index.idf.has(t)) out.set(t, Math.max(out.get(t) ?? 0, by)); };
  const known = index.idf.has(token) || sameAs(token).length > 0;
  const bases = new Map<string, number>();
  if (known) bases.set(token, 1);
  if (!known || typing) for (const t of index.idf.keys()) if (token.length >= 2 && t.length > token.length && t.startsWith(token)) bases.set(t, w.prefix);
  if (!known && bases.size === 0 && token.length >= 4) {
    const limit = token.length >= 7 ? 2 : 1;
    let best = limit + 1;
    const near: [string, number][] = [];
    for (const t of index.idf.keys()) {
      if (t.length < 3 || t.startsWith("@")) continue;
      const d = slips(token, t, limit);
      if (d === null) continue;
      near.push([t, d]);
      best = Math.min(best, d);
    }
    near.filter(([, d]) => d === best).forEach(([t]) => bases.set(t, w.typo));
  }
  bases.forEach((by, t) => {
    put(t, by);
    sameAs(t).forEach((s) => put(s, by * w.sameWord));
    const c = classOf(t);
    if (c) put(c, by * w.classWord);
  });
  return out;
}

const DEFAULT_IDF = 5;
const MIN_PART = 3;

/** An unknown word that is two known ones written together ("wildshape", "hitpoints") reads as both. */
function splitUnknown(index: Index, token: string): string[] {
  if (index.idf.has(token) || sameAs(token).length > 0) return [token];
  for (let at = MIN_PART; at <= token.length - MIN_PART; at += 1) {
    const parts = [stem(token.slice(0, at)), stem(token.slice(at))];
    if (parts.every((p) => index.idf.has(p))) return parts;
  }
  return [token];
}

/** The places that answer `query`, best first; none when nothing is close enough. `favour` lifts places (what fits the
 * open element) by a factor. */
export function search(index: Index, query: string, favour: (id: string) => number = () => 1): Hit[] {
  const tokens = [...new Set(tokensOf(query).flatMap((t) => splitUnknown(index, t)))];
  if (tokens.length === 0) return [];
  const typed = saidWords(query);
  const typing = !/\s$/.test(query);
  const last = typed.length > 0 ? stem(typed[typed.length - 1]!) : "";
  const terms = tokens.map((t) => {
    const r = readings(index, t, typing && t === last);
    const idf = Math.max(0, ...[...r].map(([x, by]) => (index.idf.get(x) ?? 0) * by));
    return { r, idf: idf || DEFAULT_IDF };
  });
  const total = terms.reduce((a, t) => a + t.idf, 0);
  const w = index.weights;
  const hits = index.entries.map((e): Hit => {
    let bag = 0;
    let covered = 0;
    for (const t of terms) {
      let best = 0;
      let share = 0;
      t.r.forEach((by, x) => {
        const tf = e.tf.get(x);
        if (!tf) return;
        best = Math.max(best, by * index.idf.get(x)! * (tf * (K1 + 1)) / (tf + K1 * (1 - B + B * e.length / index.mean)));
        share = Math.max(share, by);
      });
      bag += best;
      covered += share * t.idf;
    }
    const coverage = covered / total;
    if (coverage < MIN_COVERAGE) return { id: e.doc.id, score: 0 };
    let phrase = 0;
    for (const p of e.phrases) {
      let common = 0;
      const met = new Set<string>();
      for (const t of terms) {
        let best = 0;
        let at = "";
        t.r.forEach((by, x) => {
          const own = p.get(x);
          if (own !== undefined && by * own > best) { best = by * own; at = x; }
        });
        if (best > 0) { common += best * t.idf; met.add(at); }
      }
      if (common === 0) continue;
      let size = 0;
      p.forEach((by, x) => { if (!x.startsWith("@") || by === 1) size += (index.idf.get(x) ?? 0); });
      // the shared words against both what was typed and the whole phrase
      phrase = Math.max(phrase, common / Math.sqrt(total * Math.max(size, 0.001)));
    }
    const named = typed.every((x) => e.nameWords.some((n) => n.startsWith(x))) ? w.nameMatch * (typed.join(" ").length / Math.max(1, e.doc.title.length)) + 0.2 * w.nameMatch : 0;
    const score = (bag / total) * (0.4 + 0.6 * coverage) + w.bestPhrase * Math.min(1.2, phrase) + named;
    return { id: e.doc.id, score: score * favour(e.doc.id) };
  }).filter((h) => h.score > 0).sort((a, b) => b.score - a.score);
  const best = hits[0]?.score ?? 0;
  return hits.filter((h) => h.score >= best * MIN_OF_BEST);
}
