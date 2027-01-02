import {screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {describe,it,expect} from "vitest";
import {MockApi} from "../api/mock";
import {renderApp,seededId} from "./utils";
import {companionAttack,companionDamage,companionHeal,companionRest,playOf} from "../pages/play/companionPlay";

describe("companion play",()=>{
  it("keeps HP, resources and conditions independent while switching companions",async()=>{
    const api=new MockApi({sampleCompanions:true});
    const characterId=await seededId(api,"Brannoc");
    await api.loadCharacter({characterId});
    const before=await api.getSnapshot({characterId});
    await api.updateCompanion({characterId,companionId:"companion-2",patch:{play:{damageTaken:0,temporaryHp:2,conditions:[],resources:[{id:"focus",name:"Focus",maximum:3,used:0,recovery:"short_rest"}]}}});
    await api.saveCharacter({characterId});
    renderApp("/play",{api,openCharacterId:characterId});
    const user=userEvent.setup();
    await user.click(await screen.findByRole("tab",{name:"Companions"}));
    await user.selectOptions(screen.getByLabelText("Active companion"),"companion-2");
    const amount=screen.getByRole("spinbutton",{name:"Companion hit point amount"});
    await user.type(amount,"5");
    await user.click(screen.getByRole("button",{name:"Damage companion"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.damageTaken).toBe(3));
    await user.click(screen.getByRole("button",{name:"Spend"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.resources[0]?.used).toBe(1));
    await user.selectOptions(screen.getByLabelText("Companion condition"),"Prone");
    const conditions=screen.getByRole("button",{name:"Add"});
    await user.click(conditions);
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.conditions).toEqual(["Prone"]));
    await user.click(screen.getByRole("button",{name:"Companion Short Rest"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.resources[0]?.used).toBe(0));
    await user.selectOptions(screen.getByLabelText("Active companion"),"companion-1");
    expect(screen.queryByText("Focus")).toBeNull();
    const s=await api.getSnapshot({characterId});
    expect(s.companions[1]!.play).toEqual(before.companions[1]!.play);
    expect(s.play.hitPoints).toEqual(before.play.hitPoints);
  });
  it("activates a trait and casts a spell from the same companion pool without charging the owner",async()=>{
    const api=new MockApi({sampleCompanions:true});
    const characterId=await seededId(api,"Brannoc");
    await api.loadCharacter({characterId});
    const before=await api.getSnapshot({characterId});
    await api.updateCompanion({characterId,companionId:"companion-2",patch:{
      traits:[{name:"Empower",text:"A surge of power.",effects:[{kind:"resource_cost",resourceId:"focus",cost:2}]}],
      play:{damageTaken:0,temporaryHp:0,conditions:[],resources:[{id:"focus",name:"Focus",maximum:4,used:0,recovery:"short_rest"}],
        spells:[{id:"test-spell",name:"Ward",level:1,atWill:false,usesSlots:false,concentration:true,payments:[{resourceId:"focus",cost:2,castLevel:1}]}]}
    }});
    await api.saveCharacter({characterId});
    renderApp("/play",{api,openCharacterId:characterId});
    const user=userEvent.setup();
    await user.click(await screen.findByRole("tab",{name:"Companions"}));
    await user.selectOptions(screen.getByLabelText("Active companion"),"companion-2");
    await user.click(screen.getByRole("button",{name:"Activate Empower (2 Focus)"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.resources[0]?.used).toBe(2));
    await user.click(screen.getByRole("button",{name:"Cast Ward"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.resources[0]?.used).toBe(4));
    await waitFor(()=>expect((screen.getByRole("button",{name:"Activate Empower (2 Focus)"}) as HTMLButtonElement).disabled).toBe(true));
    expect((screen.getByRole("button",{name:"Cast Ward"}) as HTMLButtonElement).disabled).toBe(true);
    const after=await api.getSnapshot({characterId});
    expect(after.companions[2]!.play?.concentration).toBe("test-spell");
    expect(after.companions[1]!.play).toEqual(before.companions[1]!.play);
    expect(after.play.resources).toEqual(before.play.resources);
    await expect(api.updateCompanion({characterId,companionId:"companion-2",patch:{spendResource:{resourceId:"focus",cost:1}}})).rejects.toBeDefined();
    await user.click(screen.getByRole("button",{name:"Companion Short Rest"}));
    await waitFor(async()=>expect((await api.getSnapshot({characterId})).companions[2]!.play?.resources[0]?.used).toBe(0));
  });
  it("calculates HP and recognizable printed attacks without guessing missing values",async()=>{
    const api=new MockApi({sampleCompanions:true});
    const id=await seededId(api,"Brannoc");
    const s=await api.loadCharacter({characterId:id});
    const c={...s.companions[2]!,play:{...playOf(s.companions[2]!),temporaryHp:3}};
    expect(companionDamage(c,5)).toMatchObject({damageTaken:2,temporaryHp:0});
    expect(companionHeal({...c,play:companionDamage(c,5)},1).damageTaken).toBe(1);
    expect(companionRest({...playOf(c),damageTaken:4},true).damageTaken).toBe(0);
    expect(companionAttack("Melee Weapon Attack: +4 to hit. Hit: 7 (2d4 + 2) piercing damage.")).toMatchObject({modifier:4,notation:"2d4 + 2"});
    expect(companionAttack("Melee Attack Roll: +5, reach 5 ft. Hit: 8 (1d10 + 3) damage.")).toMatchObject({modifier:5,notation:"1d10 + 3"});
    expect(companionAttack("An attack with an unspecified modifier.")).toMatchObject({modifier:null,expr:null});
  });
});
