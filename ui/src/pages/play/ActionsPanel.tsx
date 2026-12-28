import type { CharacterSnapshot, PlayAction, PlayActionType, PlayResource, PlayState, PlayToggle, SpellEntry } from "../../api/contract";
import { Button } from "../../components";
import { Expander } from "../../components/controls";
import { useCharacter } from "../../state/CharacterContext";
import { AttackDetail, AttacksPanel } from "./AttacksPanel";
import { Pips, StateSwitch, StateTags, rechargeText } from "./PlayCards";
import { ElementDescription } from "./PlaySplit";
import { SpellDetail, SpellRow } from "./SpellsPanel";
import { FeatureDetail } from "./TraitsPanel";

/** What is picked on the Actions sub-tab; its description is in the pane (a sheet on phones). */
export interface ActionPick { kind: "attack" | "feature" | "state" | "spell"; id: string }

const GROUPS: { type: PlayActionType; title: string }[] = [
  { type: "action", title: "Actions" },
  { type: "bonus_action", title: "Bonus Actions" },
  { type: "reaction", title: "Reactions" },
  { type: "other", title: "Other" },
];

/** The type a stated time spends ("1 bonus action", "Reaction, which you take when..."); null for an action or a longer time. */
export function quickType(time: string | undefined): PlayActionType | null {
  if (/^\W*(1 |one )?bonus action/i.test(time ?? "")) return "bonus_action";
  if (/^\W*(1 |one )?reaction/i.test(time ?? "")) return "reaction";
  return null;
}

/** The pool a feature's use comes from and how many it takes: its own, or the points its cost names. */
export function poolOf(name: string, play: PlayState): { pool: PlayResource; uses: number } | null {
  const own = play.resources.find((r) => r.source === name && r.name === name) ?? play.resources.find((r) => r.source === name || r.name === name);
  if (own) return { pool: own, uses: 1 };
  const cost = play.resourceCosts.find((c) => c.option === name && c.cost > 0);
  const pool = cost && play.resources.find((r) => r.id === cost.resource);
  return pool ? { pool, uses: cost.cost } : null;
}

interface ReadySpell { spell: SpellEntry; other: boolean }

/** The ready spells cast with a Bonus Action or a Reaction, each once. Spells cast with an action stay on Spells. */
function quickSpells(s: CharacterSnapshot, type: PlayActionType): ReadySpell[] {
  const all = s.spellcasting.classes.flatMap((c) => c.spells.filter((x) => x.ready && quickType(x.casting?.castingTime) === type)
    .map((spell) => ({ spell, other: Boolean(c.other) })));
  return all.filter((x, i) => all.findIndex((y) => y.spell.id === x.spell.id) === i)
    .sort((a, b) => a.spell.level - b.spell.level || a.spell.name.localeCompare(b.spell.name));
}

/** States with an action type that no listed feature has (an item's, such as Boots of Speed). */
const loneStates = (play: PlayState, type: PlayActionType): PlayToggle[] =>
  play.toggles.filter((t) => quickType(t.activation) === type && !play.actions.some((a) => a.name === t.name));

/** A pool with a state (Rage) has the switch, which spends the use; any other pool is spent by the button. */
function UseControls({ name, play }: { name: string; play: PlayState }) {
  const { mutate } = useCharacter();
  const found = poolOf(name, play);
  const state = play.toggles.find((t) => t.name === name || t.id === found?.pool.id);
  if (!found) return state ? <span className="v5-ctrls"><StateSwitch t={state} /></span> : null;
  const { pool, uses } = found;
  const spend = () => void mutate((api, id) => api.spendResource({ characterId: id, resourceId: pool.id, uses }));
  return (<>
    <Pips r={pool} />
    <span className="v5-count" role="status" aria-label={`${pool.name}: ${pool.current} of ${pool.max} uses left`}>{pool.current}/{pool.max}</span>
    <span className="v5-ctrls">
      {state ? <StateSwitch t={state} />
        : <Button small disabled={pool.current < uses} aria-label={`Use ${name}`} onClick={spend}>{uses > 1 ? `Use ${uses}` : "Use"}</Button>}
    </span>
  </>);
}

function ActionRow({ name, play, selected, onSelect }: { name: string; play: PlayState; selected: boolean; onSelect: () => void }) {
  const found = poolOf(name, play);
  const state = play.toggles.find((t) => t.name === name);
  return (
    <li className={`v5-line ${selected ? "is-selected" : ""}`}>
      <button type="button" className="v5-row grow" aria-current={selected} aria-label={`${name}, description`} onClick={onSelect}>
        <span className="grow">{name}</span>
        {found && <span className="meta">{found.pool.name === name ? rechargeText(found.pool) : found.pool.name}</span>}
        {state && <StateTags t={state} />}
      </button>
      <UseControls name={name} play={play} />
    </li>
  );
}

/**
 * Actions sub-tab (GitHub #123, Jack walljumper): the attacks, then what the character can do with an action, a Bonus Action
 * or a Reaction, and its other limited-use features, each with the uses left. A group with nothing in it is not shown.
 */
export function ActionsPanel({ s, selected, onSelect }: { s: CharacterSnapshot; selected: ActionPick | null; onSelect: (p: ActionPick) => void }) {
  const { play } = s;
  const is = (kind: ActionPick["kind"], id: string) => selected?.kind === kind && selected.id === id;
  return (<>
    <AttacksPanel s={s} selectedId={selected?.kind === "attack" ? selected.id : null} onSelect={(id) => onSelect({ kind: "attack", id })} />
    {GROUPS.map(({ type, title }) => {
      const features: PlayAction[] = play.actions.filter((a) => a.types.includes(type));
      const states = loneStates(play, type);
      const spells = quickSpells(s, type);
      const count = features.length + states.length + spells.length;
      if (count === 0) return null;
      return (
        <Expander key={type} title={title} headerExtra={<span>{count}</span>}>
          <ul className="v5-list" aria-label={title}>
            {features.map((a) => <ActionRow key={a.id} name={a.name} play={play} selected={is("feature", a.id)} onSelect={() => onSelect({ kind: "feature", id: a.id })} />)}
            {states.map((t) => <ActionRow key={t.id} name={t.name} play={play} selected={is("state", t.id)} onSelect={() => onSelect({ kind: "state", id: t.id })} />)}
            {spells.map(({ spell, other }) => <SpellRow key={spell.id} spell={spell} play={play} selected={is("spell", spell.id)} onSelect={(id) => onSelect({ kind: "spell", id })} other={other} />)}
          </ul>
        </Expander>
      );
    })}
  </>);
}

/** The picked row's name, null when nothing is picked (or it is gone). */
export function actionTitle(s: CharacterSnapshot, pick: ActionPick | null): string | null {
  if (!pick) return null;
  if (pick.kind === "attack") return s.attacks.find((a) => a.id === pick.id)?.name ?? null;
  if (pick.kind === "spell") return s.spellcasting.classes.flatMap((c) => c.spells).find((x) => x.id === pick.id)?.name ?? null;
  const list: { id: string; name: string }[] = pick.kind === "state" ? s.play.toggles : s.play.actions;
  return list.find((x) => x.id === pick.id)?.name ?? null;
}

/** Description pane body of the picked row. */
export function ActionDetail({ s, pick }: { s: CharacterSnapshot; pick: ActionPick | null }) {
  if (pick?.kind === "spell") return <SpellDetail s={s} spellId={pick.id} />;
  if (pick?.kind === "feature") {
    const feature = s.play.features.find((f) => f.id === pick.id);
    if (feature) return <FeatureDetail feature={feature} />;
    // a feature's own part (Turn Undead, a Giant Ancestry's boon) is not on the features list
    const a = s.play.actions.find((x) => x.id === pick.id);
    if (a) return <ElementDescription elementId={a.id} lead={<><h1 className="v5-desc-title">{a.name}</h1><p className="v5-lead">From {a.grantedBy}</p></>} />;
  }
  if (pick?.kind === "state") {
    const t = s.play.toggles.find((x) => x.id === pick.id);
    if (t) return (<><h1 className="v5-desc-title">{t.name}</h1><p className="v5-lead">{[t.activation, t.duration].filter(Boolean).join(" · ")}</p>
      {t.effects.length > 0 && <ul>{t.effects.map((e) => <li key={e}>{e}</li>)}</ul>}</>);
  }
  return <AttackDetail s={s} attack={pick?.kind === "attack" ? s.attacks.find((a) => a.id === pick.id) : undefined} />;
}
