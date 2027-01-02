import { tryParseNotation } from "../../lib/dice";
import { useState } from "react";
import type { CharacterSnapshot, CompanionFeature, CompanionState } from "../../api/contract";
import type { CompanionPatch, CompanionPlay } from "../../api/types/character";
import { Button, IconButton } from "../../components";
import { Expander } from "../../components/controls";
import { useCharacter } from "../../state/CharacterContext";
import { CompanionOverview } from "../manage/CompanionOverview";
import { AmountControl } from "./AmountControl";
import { companionAttack, companionDamage, companionHeal, companionHp, companionRest, playOf } from "./companionPlay";
import { canSpend, traitCost } from "./companionCasting";
import { CompanionSpellPanel } from "./CompanionSpellPanel";
import { usePlayMutate } from "./playQueue";
import { D20Button } from "./rolls/RollButton";
import { useRoller } from "./rolls/RollContext";
import { RollHistoryButton } from "./rolls/RollResult";
import "../manage/companions.css";

const abilities = {str:"Strength",dex:"Dexterity",con:"Constitution",int:"Intelligence",wis:"Wisdom",cha:"Charisma"} as const;
const conditionNames = ["Blinded","Charmed","Deafened","Frightened","Grappled","Incapacitated","Invisible","Paralyzed","Petrified","Poisoned","Prone","Restrained","Stunned","Unconscious"];

function FeatureList({title,features,companion,rolls=false,activate,blocked}: {title:string;features:CompanionFeature[];companion:CompanionState;rolls?:boolean;activate?:(resourceId:string,cost:number)=>void;blocked?:boolean}) {
  const roller=useRoller();
  if (!features.length) return null;
  return <Expander title={title}><ul className="v5-list">{features.map((f,i)=>{
    const action=f.effects?.find(e=>e.kind==="combat_action");
    const structured=action?{modifier:typeof action.attackBonus==="number"?action.attackBonus:null,notation:typeof action.damage==="string"?action.damage:null,expr:typeof action.damage==="string"?tryParseNotation(action.damage):null}:null;
    const {modifier,expr,notation}=rolls?(structured??companionAttack(f.text)):{modifier:null,expr:null,notation:null};
    const label=`${companion.name || "Companion"}: ${f.name}`;
    const cost=traitCost(f);
    const pool=cost && playOf(companion).resources.find(r=>r.id===cost.resourceId);
    const damage=expr?{label:`${label} damage`,expr}:null;
    return <li className="cmp-feature" key={i}><strong>{f.name}</strong><p>{f.text}</p>
      <div className="v5-inline">
        {cost && activate && <><Button small disabled={blocked || !canSpend(playOf(companion),cost.resourceId,cost.cost)} onClick={()=>activate(cost.resourceId,cost.cost)}>Activate {f.name} ({cost.cost} {pool?.name ?? "missing resource"})</Button></>}
        {modifier!==null && <D20Button what={`${label} attack`} modifier={modifier} damage={damage} prefix="Attack"/>}
        {expr && <Button small onClick={()=>roller.dice({label:`${label} damage`,expr})}>Damage {notation}</Button>}
      </div>
    </li>;
  })}</ul></Expander>;
}

function CompanionSession({c,s}: {c:CompanionState;s:CharacterSnapshot}) {
  const roller=useRoller();
  const run=usePlayMutate();
  const {busy}=useCharacter();
  const [pending,setPending]=useState(false);
  const [condition,setCondition]=useState("");
  const p=playOf(c);
  const blocked=busy||pending;
  const patch=(patch:CompanionPatch)=>{
    if(blocked)return;
    setPending(true);
    void run((api,id)=>api.updateCompanion({characterId:id,companionId:c.id,patch})).finally(()=>setPending(false));
  };
  const save=(play:CompanionPlay)=>patch({play});
  const hp=companionHp(c);
  const knownHp=!c.hpNote && c.hp>=0;
  const availableConditions=[...new Set([...conditionNames,...s.play.conditions.map(t=>t.name)])].filter(name=>!p.conditions.includes(name));
  return <div className="pr-cols cmp-play-grid">
    <div className="cmp-play-column">
      <CompanionOverview c={c}/>
      <Expander title="Hit Points">
        {knownHp ? <div className="v5-inline">
          <div className="v5-foot hp-foot">
            <IconButton icon="minus" label={`Damage ${c.name} by 1`} variant="default" disabled={blocked||(hp<=0&&p.temporaryHp===0)} onClick={()=>save(companionDamage(c,1))}/>
            <span className="v5-exh" role="status" aria-label={`${c.name} hit points: ${hp} of ${c.hp}`}>{hp}/{c.hp}</span>
            <IconButton icon="plus" label={`Heal ${c.name} by 1`} variant="default" disabled={blocked||hp>=c.hp} onClick={()=>save(companionHeal(c,1))}/>
          </div>
          <div className="v5-foot"><AmountControl label="Companion hit point amount" max={9999} actions={[
            {label:"Damage",name:"Damage companion",run:n=>save(companionDamage(c,n)),disabled:blocked||(hp<=0&&p.temporaryHp===0)},
            {label:"Heal",name:"Heal companion",run:n=>save(companionHeal(c,n)),disabled:blocked||hp>=c.hp},
            {label:"Temp",name:"Set companion temporary HP",run:n=>save({...p,temporaryHp:n}),allowZero:true,disabled:blocked}
          ]}/></div>
          <span className="v5-note">Temporary HP: {p.temporaryHp}</span>
        </div>:<p className="v5-note">Hit points are defined by a formula: {c.hpNote}. This creature needs a numeric HP value to track damage.</p>}
      </Expander>
      <Expander title="Recovery">
        <div className="v5-inline"><Button small disabled={blocked} onClick={()=>save(companionRest(p,false))}>Companion Short Rest</Button>
          <Button small disabled={blocked} onClick={()=>save(companionRest(p,true))}>Companion Long Rest</Button></div>
        <p className="v5-note">{p.sharedRest?"This companion also rests with its owner.":"Rests affect this companion only."} A long rest restores its HP and temporary HP ends.</p>
      </Expander>
      <Expander title="Resources">
        {p.resources.length===0?<p className="v5-note">Add resource pools in Manage → Companion.</p>:<ul className="v5-list">
          {p.resources.map(r=><li className="v5-line pr-line" key={r.id}><span className="grow"><strong>{r.name}</strong><span className="v5-note" style={{display:"block"}}>{r.recovery.replace("_"," ")}</span></span>
          <span className="v5-count" role="status" aria-label={`${r.name} remaining`}>{r.maximum-r.used}/{r.maximum}</span>
          <Button small disabled={blocked||r.used>=r.maximum} onClick={()=>save({...p,resources:p.resources.map(x=>x.id===r.id?{...x,used:x.used+1}:x)})}>Spend</Button>
          {r.recovery==="recharge" && <Button small disabled={blocked||r.used===0} onClick={()=>{const expr=tryParseNotation("1d6");if(expr)patch({rechargeResource:{resourceId:r.id,roll:roller.dice({label:`${c.name}: ${r.name} recharge`,expr}).total}});}}>Recharge {r.rechargeMin??5}–6</Button>}
          <Button small disabled={blocked||r.used===0} onClick={()=>save({...p,resources:p.resources.map(x=>x.id===r.id?{...x,used:x.used-1}:x)})}>Restore</Button></li>)}
        </ul>}
      </Expander>
      <Expander title="Conditions">
        <div className="v5-inline"><select aria-label="Companion condition" value={condition} onChange={e=>setCondition(e.target.value)}><option value="">Choose condition</option>
          {availableConditions.map(name=><option key={name}>{name}</option>)}</select>
          <Button small disabled={blocked||!condition||p.conditions.length>=30} onClick={()=>{save({...p,conditions:[...p.conditions,condition]});setCondition("");}}>Add</Button></div>
        <ul className="v5-list">{p.conditions.map(name=><li key={name} className="v5-line"><span className="grow">{name}</span><Button small disabled={blocked} onClick={()=>save({...p,conditions:p.conditions.filter(n=>n!==name)})}>Remove</Button></li>)}</ul>
      </Expander>
    </div>
    <div className="cmp-play-column">
      <Expander title="Combat">
        <div className="v5-line"><span className="grow">Initiative</span><D20Button what={`${c.name} initiative`} modifier={c.initiative}/></div>
        <div className="cmp-play-checks">{Object.entries(c.abilities).map(([key,score])=><div key={key} className="cmp-stat">
          <span>{key.toUpperCase()}</span><strong>{score}</strong><D20Button what={`${c.name} ${abilities[key as keyof typeof abilities]} check`} modifier={Math.floor((score-10)/2)}/>
        </div>)}</div>
      </Expander>
      <FeatureList title="Actions" features={c.actions} companion={c} rolls blocked={blocked} activate={(resourceId,cost)=>patch({spendResource:{resourceId,cost}})}/>
      <FeatureList title="Bonus Actions" features={c.bonusActions??[]} companion={c} rolls blocked={blocked} activate={(resourceId,cost)=>patch({spendResource:{resourceId,cost}})}/>
      <FeatureList title="Reactions" features={c.reactions} companion={c} rolls blocked={blocked} activate={(resourceId,cost)=>patch({spendResource:{resourceId,cost}})}/>
      <Expander title="Saving Throws"><ul className="v5-list">{c.saves.map(r=><li key={r.name} className="v5-line pr-companion-skill-row"><span className="grow">{r.name}</span><D20Button what={`${c.name} ${r.name} save`} modifier={r.bonus}/></li>)}</ul></Expander>
      <Expander title="Skills"><ul className="v5-list">{c.skills.map(r=><li key={r.name} className="v5-line pr-companion-skill-row"><span className="grow">{r.name}</span><D20Button what={`${c.name} ${r.name} check`} modifier={r.bonus}/></li>)}</ul></Expander>
      <CompanionSpellPanel play={p} companion={c} blocked={blocked} patch={patch}/>
      <FeatureList title="Traits" features={c.traits.filter(f=>!f.effects?.some(e=>e.kind==="combat_action"))} companion={c} blocked={blocked} activate={(resourceId,cost)=>patch({spendResource:{resourceId,cost}})}/>
      <FeatureList title="Defenses" features={c.defenses} companion={c}/>
      <Expander title="Senses and Movement">
        <p>Passive Perception: {c.passivePerception}</p><p>{c.senses || "No special senses"}</p>
        <p>{[["Walk",c.speed],["Fly",c.flySpeed],["Swim",c.swimSpeed],["Climb",c.climbSpeed],["Burrow",c.burrowSpeed]].filter(([,n])=>Number(n)>0).map(([name,n])=>`${name} ${n} ft`).join(" · ")}</p>
        <p>Languages: {c.languages}</p>
      </Expander>
    </div>
  </div>;
}

export function CompanionsPanel({s}: {s:CharacterSnapshot}) {
  const [id,setId]=useState<string|null>(null);
  const list=s.companions??[];
  const c=list.find(x=>x.id===id)??list[0];
  if(!c)return null;
  return <div className="cmp-play"><div className="pr-bar cmp-play-toolbar">
    <label>Companion <select aria-label="Active companion" value={c.id} onChange={e=>setId(e.target.value)}>{list.map(x=><option key={x.id} value={x.id}>{x.name||x.creature?.name||"Companion"}</option>)}</select></label>
    <RollHistoryButton characterId={s.id}/>
  </div><CompanionSession key={c.id} c={c} s={s}/></div>;
}
