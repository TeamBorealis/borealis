import { useState } from "react";
import type { CompanionFeature } from "../../api/contract";
import { Button, Modal, TextArea, TextField } from "../../components";
import type { CompanionResource } from "../../api/types/character";
import { traitCost } from "../play/companionCasting";
import { MgSection } from "./Field";
import { MgIcon } from "./mgIcons";

/** Mirrors the backend limits (`borealis_character::companions`). */
const MAX_NAME = 60;
const MAX_TEXT = 2000;
const MAX_TRAITS = 30;

interface Editing { at: number | null; trait: CompanionFeature }

function TraitDialog({ editing, resources, onSave, onClose }: { editing: Editing; resources: CompanionResource[]; onSave: (t: CompanionFeature) => void; onClose: () => void }) {
  const [t, setT] = useState(editing.trait);
  const cost = traitCost(t);
  const setCost = (id: string, amount: number) => setT({...t, effects:[...(t.effects ?? []).filter(e=>e.kind !== "resource_cost"), ...(id?[{kind:"resource_cost",resourceId:id,cost:amount}]:[])]});
  const action = t.effects?.find(e=>e.kind==="combat_action");
  const setAction = (next: Record<string,unknown>|null) => setT({...t,effects:[...(t.effects??[]).filter(e=>e.kind!=="combat_action"),...(next?[{...next,kind:"combat_action"}]:[])]});
  const ok = t.name.trim().length > 0 && (!cost || (Number.isInteger(cost.cost) && cost.cost > 0 && cost.cost<=9999));
  return (
    <Modal title={editing.at === null ? "New trait" : `Edit ${editing.trait.name}`} onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" disabled={!ok} onClick={() => onSave(t)}>Save</Button></>}>
      <div className="stack">
        <TextField label="Name" value={t.name} maxLength={MAX_NAME} data-autofocus onChange={(e) => setT({ ...t, name: e.target.value })} />
        <TextArea label="Text" value={t.text} maxLength={MAX_TEXT} onChange={(e) => setT({ ...t, text: e.target.value })} />
        <TextField label="Source (optional)" value={t.source ?? ""} maxLength={256}
          onChange={(e) => setT({ ...t, source: e.target.value || undefined })} />
        <label>Combat action <select value={String(action?.actionKind??"")} onChange={e=>setAction(e.target.value?{...action,actionKind:e.target.value}:null)}>
          <option value="">Trait only</option><option value="action">Action</option><option value="bonus_action">Bonus action</option><option value="reaction">Reaction</option>
        </select></label>
        {action && <><TextField label="Attack bonus (optional)" type="number" value={String(action.attackBonus??"")} onChange={e=>setAction({...action,attackBonus:e.target.value===""?null:Number(e.target.value)})}/>
          <TextField label="Damage dice (optional)" value={String(action.damage??"")} onChange={e=>setAction({...action,damage:e.target.value})}/></>}
        <label>Activation resource <select aria-label="Activation resource" value={cost?.resourceId ?? ""} onChange={e=>setCost(e.target.value,cost?.cost ?? 1)}>
          <option value="">None (no resource cost)</option>
          {cost && !resources.some(r=>r.id===cost.resourceId) && <option value={cost.resourceId}>Missing resource ({cost.resourceId})</option>}
          {resources.filter(r=>r.slotLevel===undefined).map(r=><option key={r.id} value={r.id}>{r.name}</option>)}
        </select></label>
        {cost && <TextField label="Activation cost" type="number" min={1} max={9999} value={String(cost.cost)} onChange={e=>setCost(cost.resourceId,Number(e.target.value))}/>}
      </div>
    </Modal>
  );
}

/**
 * The selected companion's own traits (GitHub #13): Add Trait, then one card per trait with Edit and Remove, in the Attacks tab's
 * card style. The list is saved whole on every change.
 */
export function CompanionTraits({ traits, grantedTraits = [], resources = [], onChange }: { resources?: CompanionResource[]; traits: CompanionFeature[]; grantedTraits?: CompanionFeature[]; onChange: (next: CompanionFeature[]) => void }) {
  const [editing, setEditing] = useState<Editing | null>(null);
  const save = (t: CompanionFeature) => {
    const at = editing?.at ?? null;
    setEditing(null);
    onChange(at === null ? [...traits, t] : traits.map((old, i) => (i === at ? t : old)));
  };
  return (
    <MgSection title="Traits" sub="Improvements granted by class features and your own custom traits. The creature's original traits remain in its stat block.">
      {grantedTraits.length > 0 && (
        <div className="cmp-granted-traits">
          <h3>Granted by features</h3>
          <ul className="atk-list" aria-label="Traits granted by features">
            {grantedTraits.map((t, i) => (
              <li key={`granted-${i}-${t.name}`} className="atk cmp-trait">
                <div className="info">
                  <h3>{t.name}</h3>
                  {t.text && <p>{t.text}</p>}
                  {t.source && <span className="ap-tags"><span className="ap-tag">Source: {t.source}</span></span>}
                  {traitCost(t) && <p>Activation: {traitCost(t)!.cost} {resources.find(r=>r.id===traitCost(t)!.resourceId)?.name ?? "missing resource"}</p>}
                  {t.effects && t.effects.length > 0 && <span className="ap-tags"><span className="ap-tag">{t.effects.length} mechanical effect{t.effects.length === 1 ? "" : "s"}</span></span>}
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className="mg-toolbar" role="toolbar" aria-label="Trait actions">
        <button type="button" className="mg-tool wide cmp-tool" disabled={traits.length >= MAX_TRAITS} onClick={() => setEditing({ at: null, trait: { name: "", text: "" } })}>
          <MgIcon name="plus" />Add Trait
        </button>
      </div>
      {traits.length > 0 && (
        <ul className="atk-list" aria-label="Traits">
          {traits.map((t, i) => (
            <li key={`${i}-${t.name}`} className="atk cmp-trait">
              <div className="info">
                <h3>{t.name}</h3>
                {t.text && <p>{t.text}</p>}
                {t.source && <span className="ap-tags"><span className="ap-tag">Source: {t.source}</span></span>}
                {traitCost(t) && <p>Activation: {traitCost(t)!.cost} {resources.find(r=>r.id===traitCost(t)!.resourceId)?.name ?? "missing resource"}</p>}
                  {t.effects && t.effects.length > 0 && <span className="ap-tags"><span className="ap-tag">{t.effects.length} mechanical effect{t.effects.length === 1 ? "" : "s"}</span></span>}
              </div>
              <span className="btns">
                <button type="button" aria-label={`Edit ${t.name}`} title={`Edit ${t.name}`} onClick={() => setEditing({ at: i, trait: t })}><MgIcon name="edit" /></button>
                <button type="button" aria-label={`Remove ${t.name}`} title={`Remove ${t.name}`} onClick={() => onChange(traits.filter((_, j) => j !== i))}><MgIcon name="cardMinus" /></button>
              </span>
            </li>
          ))}
        </ul>
      )}
      {editing && <TraitDialog resources={resources} editing={editing} onSave={save} onClose={() => setEditing(null)} />}
    </MgSection>
  );
}
