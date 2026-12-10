// Sheet designs for the web mock (#87, spec §9): the manifests the app ships (crates/borealis-sheet/designs), Auto by
// the highest class with the Rust reason wording (`borealis_sheet::design::resolve`), and an ink-use estimate.
import type { ClassLevelInfo } from "../types/character";
import type { DesignInfo, DesignKind, DesignSummary, InkUse } from "../types/sheetLayout";

interface Manifest {
  id: string;
  kind: DesignKind;
  name: string;
  extends?: string;
  match?: { classNames?: string[]; subclassNames?: string[] };
  colors?: { accent?: string };
  override?: { accent?: string };
}

const MANIFESTS: Manifest[] = Object.values(
  import.meta.glob<Manifest>("../../../../crates/borealis-sheet/designs/*.design.json", { eager: true, import: "default" }),
);

/** A resolved design: what the pickers and the preview need. */
export interface MockDesign {
  id: string;
  name: string;
  kind: DesignKind;
  classId: string | null;
  className: string | null;
  accent: string;
  classNames: string[];
  subclassNames: string[];
}

function build(): MockDesign[] {
  const byId = new Map(MANIFESTS.map((m) => [m.id, m]));
  return MANIFESTS.map((m) => {
    const parent = m.kind === "expansion" && m.extends ? byId.get(m.extends) : undefined;
    const accent = m.override?.accent ?? m.colors?.accent ?? parent?.colors?.accent ?? "#B38000";
    return {
      id: m.id, name: m.name, kind: m.kind,
      classId: m.kind === "class" ? m.id : parent?.id ?? null,
      className: m.kind === "class" ? m.name : parent?.name ?? null,
      accent: accent.toUpperCase(),
      classNames: m.match?.classNames ?? parent?.match?.classNames ?? [],
      subclassNames: m.match?.subclassNames ?? [],
    };
  });
}

export const MOCK_DESIGNS: readonly MockDesign[] = build();

const GENERAL: MockDesign = MOCK_DESIGNS.find((d) => d.kind === "general")
  ?? { id: "general", name: "Borealis", kind: "general", classId: null, className: null, accent: "#B38000", classNames: [], subclassNames: [] };

/** "Borealis", "Wizard" or "Wizard · Evoker". */
export const designLabel = (d: MockDesign): string => (d.kind === "expansion" && d.className ? `${d.className} · ${d.name}` : d.name);

/** Picker order: general, then each class by name followed by its expansions (`list_designs`). */
export function listMockDesigns(): DesignSummary[] {
  const summary = (d: MockDesign): DesignSummary => ({ id: d.id, name: d.name, kind: d.kind, classId: d.kind === "expansion" ? d.classId : null, accent: d.accent });
  const classes = MOCK_DESIGNS.filter((d) => d.kind === "class").sort((a, b) => a.name.localeCompare(b.name));
  const out = [summary(GENERAL)];
  for (const c of classes) {
    out.push(summary(c));
    out.push(...MOCK_DESIGNS.filter((d) => d.kind === "expansion" && d.classId === c.id).sort((a, b) => a.name.localeCompare(b.name)).map(summary));
  }
  return out;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const classLabel = (c: ClassLevelInfo) => `${c.name ?? ""} ${c.level}`;

/** Highest level; a tie goes to the class taken first (the main class, then list order). */
function primary(classes: ClassLevelInfo[]): ClassLevelInfo | null {
  const real = classes.filter((c) => c.name && c.level > 0);
  return real.reduce<ClassLevelInfo | null>((best, c) => {
    if (!best || c.level > best.level) return c;
    if (c.level === best.level && c.isMain && !best.isMain) return c;
    return best;
  }, null);
}

function whyPrimary(p: ClassLevelInfo, classes: ClassLevelInfo[]): string {
  const others = classes.filter((c) => c !== p && c.name && c.level > 0);
  if (others.length === 0) return `${classLabel(p)} is the only class`;
  const list = others.map(classLabel).join(", ");
  return others.some((c) => c.level === p.level)
    ? `${classLabel(p)} is the starting class of the highest level (${list})`
    : `${classLabel(p)} is the highest class (${list})`;
}

/** Auto (§9.2), with the Rust reason wording. */
function auto(classes: ClassLevelInfo[]): { design: MockDesign; reason: string } {
  const p = primary(classes);
  if (!p) return { design: GENERAL, reason: "Borealis design: the character has no class yet" };
  const name = p.name ?? "";
  const why = whyPrimary(p, classes);
  const cls = MOCK_DESIGNS.find((d) => d.kind === "class" && d.classNames.some((n) => same(n, name)));
  if (!cls) return { design: GENERAL, reason: `Borealis design: ${why}, and ${name} has no class design` };
  const sub = p.subclass?.name;
  const exp = sub ? MOCK_DESIGNS.find((d) => d.kind === "expansion" && d.classId === cls.id && d.subclassNames.some((n) => same(n, sub))) : undefined;
  if (exp && sub) return { design: exp, reason: `${designLabel(exp)} expansion: ${why}, and its subclass ${sub} has an expansion` };
  return { design: cls, reason: `${designLabel(cls)} design: ${why}` };
}

/** `resolve_design(DesignChoice::from_stored(choice), classes)`. */
export function resolveMockDesign(choice: string, classes: ClassLevelInfo[]): { design: MockDesign; reason: string; fellBack: boolean } {
  const v = choice.trim();
  if (v === "" || same(v, "borealis") || v === "general") return { design: GENERAL, reason: "Borealis design, chosen for this character", fellBack: false };
  if (same(v, "auto")) return { ...auto(classes), fellBack: false };
  const d = MOCK_DESIGNS.find((x) => x.id === v);
  if (d) return { design: d, reason: `${designLabel(d)} design, chosen for this character`, fellBack: false };
  const a = auto(classes);
  return { design: a.design, reason: `The design "${v}" is not available on this device, so Auto is used. ${a.reason}`, fellBack: true };
}

/** A rough ink-use estimate (the app measures it per design and paper): light up to 45, the background after. */
export function mockInkUse(amount: number, ink: boolean): InkUse {
  const a = Math.max(0, Math.min(100, amount));
  const raw = a <= 45 ? a * 0.05 : 2.25 + (a - 45) * 0.15;
  const percent = Math.round(raw * (ink ? 0.7 : 1) * 10) / 10;
  const tier = percent <= 4 ? "low" : percent <= 9 ? "medium" : "high";
  return { tier, percent, pdfKb: Math.round(a * 1.8) };
}

/** `designInfo` for a character. */
export function mockDesignInfo(choice: string, classes: ClassLevelInfo[], amount: number, followsDefault: boolean, ink: boolean): DesignInfo {
  const r = resolveMockDesign(choice, classes);
  return {
    choice: same(choice, "auto") ? "auto" : choice.trim() === "" || choice === "general" ? "borealis" : choice,
    design: { id: r.design.id, name: r.design.name, label: designLabel(r.design), accent: r.design.accent, kind: r.design.kind },
    reason: r.reason, fellBack: r.fellBack, artAmount: amount, artFollowsDefault: followsDefault, inkUse: mockInkUse(amount, ink),
  };
}
