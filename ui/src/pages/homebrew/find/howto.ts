import type { Ruleset } from "../../../api/contract";

/**
 * "How do I" answers of the creator's search: things a player asks for that no rule is named after. Each opens a rule
 * with what is known already filled in, and says what is left to do. Every one follows how the bundled SRD writes it.
 */
export interface HowTo {
  id: string;
  title: string;
  /** The rule it opens. */
  rule: string;
  /** What is left to do, in one or two sentences. */
  hint: string;
  /** The rule's fields to start with, for the element's edition. */
  preset?: (edition: Ruleset | null) => Readonly<Record<string, unknown>>;
  /** The statistic family it changes, so the skill or ability in the search is filled in too. */
  statFamily?: string;
  body: string;
}

export const HOW_TO: readonly HowTo[] = [
  {
    id: "damageResistance", title: "Give a damage resistance or immunity", rule: "grant",
    hint: "Under What it gives, search for Resistance or Immunity and pick the damage type, such as Resistance (Fire).",
    body: "Take half damage or no damage from a damage type.",
  },
  {
    id: "giveProficiency", title: "Give a proficiency", rule: "grant",
    hint: "Under What it gives, search for the skill, tool, weapon or armor. To let the player choose, use Lets the player choose instead.",
    body: "Skill, tool, weapon, armor or saving throw proficiency.",
  },
  {
    id: "giveLanguage", title: "Give a language", rule: "grant",
    hint: "Under What it gives, search for the language. To let the player choose, use Lets the player choose instead.",
    body: "Speak, read and write a language.",
  },
  {
    id: "chooseProficiency", title: "Let the player choose a skill, tool or language", rule: "select",
    hint: "Set What to choose to Proficiency or Language, then narrow the offer under From.",
    body: "Pick proficiencies or languages from a set.",
  },
  {
    id: "swapSkillAbility", title: "Use a different ability for a skill", rule: "stat", statFamily: "{skill}:misc",
    hint: "Add this rule twice on the skill's bonus: once by the new ability's modifier, once minus the usual ability's modifier. To add an ability on top instead, use Bonus to skills.",
    body: "Replace the ability a skill check uses with another ability.",
  },
  {
    id: "hpPerLevel", title: "More hit points at every level", rule: "stat",
    hint: "This adds 1 hit point per character level. Add the rule again for 2 per level.",
    preset: () => ({ name: "hp", value: "level" }),
    body: "Hit point maximum goes up with each level.",
  },
  {
    id: "extraAttack", title: "Attack more than once (Extra Attack)", rule: "stat",
    hint: "Set From level to the level it starts at. For more attacks later, add the rule again with a higher number.",
    // the SRD 5.1 classes count the added attacks, the SRD 5.2.1 classes all of them
    preset: (edition) => (edition === "dnd2014"
      ? { name: "attacks:extra", value: "1", bonus: "extra attack" }
      : { name: "extra attack:count", value: "2", bonus: "extra attack" }),
    body: "Two attacks when taking the Attack action.",
  },
];
