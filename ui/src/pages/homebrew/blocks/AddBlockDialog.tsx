import { useMemo, useState } from "react";
import type { HomebrewBlockSpec, HomebrewKindDescriptor } from "../../../api/contract";
import { Button, CheckBox, Dialog, Expander, SearchInput } from "../../../components";
import { useCreatorEnv } from "../env";
import { isRulePlace, memberOf, type RuleStart, ruleStart } from "../find/places";
import { useFinder } from "../find/useFinder";
import "../find/find.css";

/** The Add menu's entries (spec 6.2, hc-wb05): only `kinds` when given (a toggle's effects); effect-only kinds only there;
 * core-rule kinds only when asked for. */
export function offeredBlocks(catalog: readonly HomebrewBlockSpec[], kinds: readonly string[] | undefined, showCore: boolean): HomebrewBlockSpec[] {
  return catalog.filter((b) => (kinds ? kinds.includes(b.kind) : !b.effectOnly) && (showCore || !b.coreOnly));
}

/** Groups in catalog order, Common first. */
export function addMenuGroups(blocks: readonly HomebrewBlockSpec[]): { id: string; label: string; blocks: HomebrewBlockSpec[] }[] {
  const common = blocks.filter((b) => b.common);
  const groups = new Map<string, { id: string; label: string; blocks: HomebrewBlockSpec[] }>();
  for (const b of blocks) {
    if (b.common) continue;
    const g = groups.get(b.group) ?? { id: b.group, label: b.groupLabel, blocks: [] };
    groups.set(b.group, { ...g, blocks: [...g.blocks, b] });
  }
  return [...(common.length ? [{ id: "common", label: "Common", blocks: common }] : []), ...groups.values()];
}

const NO_KINDS: readonly HomebrewKindDescriptor[] = [];
const MOST_FOUND = 12;

/** A found rule: its kind, the name it was found under, and what is known of it. */
interface FoundRule { id: string; label: string; spec: HomebrewBlockSpec; start?: RuleStart }

/**
 * The Add menu (spec 6.2): the rule kinds in plain words, Common first, the rest under their groups ("More"), with a
 * search in the player's own words (the creator's search, for rules only). Experts can show the core-rule blocks. A bottom sheet on phones.
 */
export function AddBlockDialog({ kinds, onPick, onClose }: { kinds?: readonly string[]; onPick: (spec: HomebrewBlockSpec, known?: RuleStart) => void; onClose: () => void }) {
  const env = useCreatorEnv();
  const [query, setQuery] = useState("");
  const [showCore, setShowCore] = useState(false);
  const { finder } = useFinder(true, NO_KINDS, true);
  const offered = useMemo(() => offeredBlocks(env.blocks, kinds, showCore), [env.blocks, kinds, showCore]);
  const groups = useMemo(() => addMenuGroups(offered), [offered]);
  const typed = query.trim().toLowerCase();
  const found = useMemo((): FoundRule[] => {
    if (!typed) return [];
    const words = typed.split(/\s+/);
    // by meaning, then those with the typed letters in their name (found while the search still loads too)
    const meant = (finder?.find(query) ?? []).filter(isRulePlace).flatMap((p): FoundRule[] => {
      const start = p.effectOnly ? { kind: p.key, preset: {} } : ruleStart(p, query, env.edition);
      const spec = offered.find((b) => b.kind === start.kind);
      return spec ? [{ id: p.id, label: p.group === "stat" ? memberOf(p, query)?.label ?? p.title : p.title, spec, start }] : [];
    }).slice(0, MOST_FOUND);
    const named = offered.filter((b) => words.every((w) => `${b.label} ${b.groupLabel}`.toLowerCase().includes(w)))
      .map((spec): FoundRule => ({ id: `rule:${spec.kind}`, label: spec.label, spec }));
    return [...meant, ...named.filter((n) => !meant.some((m) => m.id === n.id))];
  }, [typed, query, finder, offered, env.edition]);
  return (
    <Dialog title="Add a rule" onClose={onClose} className="hb-add-block" footer={<Button onClick={onClose}>Cancel</Button>}>
      <SearchInput label="Search rules" value={query} onChange={setQuery} data-autofocus />
      {env.blocks.length === 0 && <p className="pick-empty">The rule kinds are loading.</p>}
      <div className="hb-stat-groups">
        {typed && (
          <ul className="hb-stat-list" aria-label="Rules found">
            {found.map((f) => (
              <li key={f.id}><button type="button" className="hb-stat-row" onClick={() => onPick(f.spec, f.start)}>
                {f.label}{f.label !== f.spec.label && <span className="hb-find-path">{f.spec.label}</span>}
              </button></li>
            ))}
          </ul>
        )}
        {typed && found.length === 0 && env.blocks.length > 0 && <p className="pick-empty" role="status">No rule matches. Try other words, or fewer.</p>}
        {!typed && groups.map((g) => (
          <Expander key={g.id} title={g.id === "common" ? "COMMON" : g.label.toUpperCase()} defaultOpen={g.id === "common" || !!kinds}>
            <ul className="hb-stat-list" aria-label={g.label}>
              {g.blocks.map((b) => (
                <li key={b.kind}><button type="button" className="hb-stat-row" onClick={() => onPick(b)}>{b.label}</button></li>
              ))}
            </ul>
          </Expander>
        ))}
      </div>
      {env.expert && !kinds && (
        <label className="hb-inline-check"><CheckBox checked={showCore} onChange={(e) => setShowCore(e.target.checked)} />Show core-rule blocks</label>
      )}
    </Dialog>
  );
}
