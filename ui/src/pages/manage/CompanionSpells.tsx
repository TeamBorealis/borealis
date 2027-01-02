import { useState } from "react";
import type { CompanionFeature, CompanionPlay, CompanionSpell, CompanionSpellPayment } from "../../api/types/character";
import type { Ruleset } from "../../api/contract";
import { Button, Modal, SearchInput, TextField, useToast } from "../../components";
import { useApi } from "../../state/ApiContext";
import { useAsync } from "../../state/useAsync";
import { MgSection } from "./Field";

function SpellPicker({ruleset,used,onPick,onClose}:{ruleset:Ruleset;used:string[];onPick:(s:CompanionSpell)=>void;onClose:()=>void}) {
  const api=useApi();
  const [query,setQuery]=useState("");
  const found=useAsync(()=>api.searchCompendium({query:{query,types:["spell"],ruleset,limit:50,offset:0}}),[api,query,ruleset]);
  return <Modal title="Add companion spell" onClose={onClose} footer={<Button onClick={onClose}>Cancel</Button>}>
    <SearchInput label="Search spells" value={query} onChange={setQuery}/>
    {found.error && <p role="alert">{found.error}</p>}
    <ul className="cmp-picker-list">{(found.data?.items??[]).filter(s=>!used.includes(s.id)).map(s=><li key={s.id}><button type="button" onClick={()=>onPick({id:s.id,name:s.name,level:s.level??0,atWill:true,usesSlots:false,concentration:s.spell?.concentration??false,payments:[]})}><strong>{s.name}</strong><span>Level {s.level??0} · {s.sourceName}</span></button></li>)}</ul>
  </Modal>;
}

function SpellEditor({spell,play,onSave,onClose}:{spell:CompanionSpell;play:CompanionPlay;onSave:(s:CompanionSpell)=>void;onClose:()=>void}) {
  const [s,setS]=useState(spell);
  const pools=play.resources.filter(p=>p.slotLevel===undefined);
  const change=(i:number,v:Partial<CompanionSpellPayment>)=>setS({...s,payments:s.payments.map((p,j)=>i===j?{...p,...v}:p)});
  const valid=(s.atWill||s.usesSlots||s.payments.length>0) && s.payments.every(p=>!!p.resourceId&&Number.isInteger(p.cost)&&p.cost>=1&&p.cost<=9999&&Number.isInteger(p.castLevel)&&p.castLevel>=s.level&&p.castLevel<=9) && new Set(s.payments.map(p=>p.resourceId+":"+p.castLevel)).size===s.payments.length;
  return <Modal title={s.name} onClose={onClose} footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" disabled={!valid} onClick={()=>onSave(s)}>Save Spell</Button></>}>
    <div className="stack">
      <p>Level {s.level} · Choose how this companion may cast the spell.</p>
      <label><input type="checkbox" checked={s.atWill} onChange={e=>setS({...s,atWill:e.target.checked})}/> At will (no cost)</label>
      {s.level>0 && <label><input type="checkbox" checked={s.usesSlots} onChange={e=>setS({...s,usesSlots:e.target.checked})}/> Use spell slots (including higher levels)</label>}
      <label><input type="checkbox" checked={s.concentration} onChange={e=>setS({...s,concentration:e.target.checked})}/> Requires concentration</label>
      <strong>Resource casting</strong>
      <p className="mg-sub">For daily uses, add a long-rest resource; for mana or charges, use the appropriate points pool. Add a row for each permitted casting level.</p>
      {s.payments.map((p,i)=><div key={i} className="v5-inline">
        <label>Resource <select aria-label={`Spell resource ${i+1}`} value={p.resourceId} onChange={e=>change(i,{resourceId:e.target.value})}>{!pools.some(r=>r.id===p.resourceId)&&<option value={p.resourceId}>Missing resource</option>}{pools.map(r=><option key={r.id} value={r.id}>{r.name}</option>)}</select></label>
        <TextField label={`Cost ${i+1}`} type="number" min={1} max={9999} value={String(p.cost)} onChange={e=>change(i,{cost:Number(e.target.value)})}/>
        <TextField label={`Cast level ${i+1}`} type="number" min={s.level} max={9} value={String(p.castLevel)} onChange={e=>change(i,{castLevel:Number(e.target.value)})}/>
        <Button small onClick={()=>setS({...s,payments:s.payments.filter((_,j)=>i!==j)})}>Remove</Button>
      </div>)}
      <Button small disabled={!pools.length||s.payments.length>=30} onClick={()=>setS({...s,payments:[...s.payments,{resourceId:pools[0]!.id,cost:1,castLevel:s.level}]})}>Add Resource Method</Button>
    </div>
  </Modal>;
}

type MonsterSpellBlock = {save_dc?:number;attack_bonus?:number;lists:{frequency:"at_will"|{per_day:{uses:number;each:boolean}};spells:{name:string;id?:string;note?:string}[]}[]};
export function CompanionSpells({play,creatureId,features,ruleset,busy,onChange}:{play:CompanionPlay;creatureId?:string;features:CompanionFeature[];ruleset:Ruleset;busy?:boolean;onChange:(p:CompanionPlay)=>void}) {
  const api=useApi();
  const toast=useToast();
  const [importing,setImporting]=useState(false);
  const blocks=features.flatMap(f=>(f.effects??[]).filter(e=>e.kind==="spellcasting_block").map(e=>e.block as MonsterSpellBlock));
  const importSpells=async()=>{
    if(importing)return;
    setImporting(true);
    let missed=0,added=0;
    const next={...play,spellSaveDc:play.spellSaveDc??blocks[0]?.save_dc,spellAttackBonus:play.spellAttackBonus??blocks[0]?.attack_bonus,spells:[...(play.spells??[])],resources:[...play.resources]};
    try {
      for(const [bi,b] of blocks.entries()) for(const [li,l] of b.lists.entries()) for(const [si,ref] of l.spells.entries()) {
        if(!ref.id || ref.note || next.spells.length>=100){missed++;continue;}
        if(next.spells.some(s=>s.id===ref.id))continue;
        let el;
        try {el=await api.getElement({elementId:ref.id});} catch {missed++;continue;}
        if(el.type!=="spell"||el.level===undefined){missed++;continue;}
        const poolId="native-"+(creatureId??"creature").slice(-30)+"-"+bi+"-"+li;
        const payments:CompanionSpellPayment[]=[];
        if(l.frequency!=="at_will") {
          const {uses,each}=l.frequency.per_day;
          const id=poolId+(each?"-"+si:"");
          if(!next.resources.some(p=>p.id===id)){
            if(next.resources.length>=30){missed++;continue;}
            next.resources.push({id,name:(each?ref.name:"Shared spell uses").slice(0,60),maximum:uses,used:0,recovery:"long_rest"});
          }
          payments.push({resourceId:id,cost:1,castLevel:el.level});
        }
        next.spells.push({id:el.id,name:el.name,level:el.level,atWill:l.frequency==="at_will",usesSlots:false,concentration:el.spell?.concentration??false,payments});
        added++;
      }
      onChange(next);
      toast.push(`Imported ${added} spell(s).${missed?` ${missed} spell entries need manual configuration (see stat block).`:""}`);
    } finally {setImporting(false);}
  };
  const [picker,setPicker]=useState(false);
  const [editing,setEditing]=useState<CompanionSpell|null>(null);
  const spells=play.spells??[];
  return <MgSection title="Spellcasting" sub="Configure only the spells this companion can cast. Its slots, uses and concentration are independent.">
    <div className="mg-grid">
      <TextField key={String(play.spellSaveDc)} label="Spell save DC" type="number" min={1} max={99} defaultValue={play.spellSaveDc??""} onBlur={e=>{const v=e.target.value?Number(e.target.value):null;if(v!==play.spellSaveDc&&(v===null||Number.isInteger(v)&&v>=1&&v<=99))onChange({...play,spellSaveDc:v});}}/>
      <TextField key={String(play.spellAttackBonus)} label="Spell attack bonus" type="number" min={-99} max={99} defaultValue={play.spellAttackBonus??""} onBlur={e=>{const v=e.target.value?Number(e.target.value):null;if(v!==play.spellAttackBonus&&(v===null||Number.isInteger(v)&&Math.abs(v)<=99))onChange({...play,spellAttackBonus:v});}}/>
    </div>
    {blocks.length>0&&<Button small disabled={busy||importing} onClick={()=>void importSpells()}>Import Creature Spells</Button>}
    <Button small disabled={busy||spells.length>=100} onClick={()=>setPicker(true)}>Add Spell</Button>
    <ul className="atk-list">{spells.map(s=><li className="atk" key={s.id}><div className="info"><h3>{s.name}</h3><p>Level {s.level} · {[s.atWill&&"At will",s.usesSlots&&"Spell slots",s.payments.length>0&&"Resource casting"].filter(Boolean).join(" · ")}</p></div>{s.source?<span>Granted by content</span>:<span className="btns"><Button small disabled={busy} onClick={()=>setEditing(s)}>Edit</Button><Button small disabled={busy} onClick={()=>onChange({...play,spells:spells.filter(x=>x.id!==s.id),concentration:play.concentration===s.id?null:play.concentration})}>Remove</Button></span>}</li>)}</ul>
    {picker&&<SpellPicker ruleset={ruleset} used={spells.map(s=>s.id)} onClose={()=>setPicker(false)} onPick={s=>{setPicker(false);setEditing(s);}}/>}
    {editing&&<SpellEditor spell={editing} play={play} onClose={()=>setEditing(null)} onSave={s=>{onChange({...play,spells:spells.some(x=>x.id===s.id)?spells.map(x=>x.id===s.id?s:x):[...spells,s]});setEditing(null);}}/>}
  </MgSection>;
}
