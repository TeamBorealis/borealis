import { createContext, type ReactNode, useContext, useEffect } from "react";
import { fieldDomId } from "../problems";
import type { RuleStart } from "./places";

/** Where the search is taking the creator, once the element and sub-tab are open: a field, or a new rule in a list. */
export interface FindTarget {
  /** The part of the open element that holds it (a feature's key); "" = the element itself. */
  owner: string;
  field: string;
  /** A new rule of this kind, with its fields filled in as far as they are known. */
  rule?: RuleStart;
  /** What to show when the field is not on screen: the first of these selectors that is. */
  orElse?: readonly string[];
}

interface Finding {
  target: FindTarget | null;
  done: () => void;
}

const Target = createContext<Finding>({ target: null, done: () => undefined });
const Owner = createContext("");

export const FindTargetProvider = ({ value, children }: { value: Finding; children: ReactNode }) => <Target.Provider value={value}>{children}</Target.Provider>;
/** Marks the fields and rules inside as those of the part `owner`. */
export const FindOwner = ({ owner, children }: { owner: string; children: ReactNode }) => <Owner.Provider value={owner}>{children}</Owner.Provider>;

/** Opens the part the search leads to, when this list has it. */
export function useOpenFoundPart(has: (key: string) => boolean, open: (key: string) => void): void {
  const { target } = useContext(Target);
  useEffect(() => {
    if (target?.owner && has(target.owner)) open(target.owner);
  }, [target]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** Starts the rule the search leads to, when this is its list and `ready` (the rule kinds are loaded). */
export function useStartFoundRule(ready: boolean, start: (rule: RuleStart) => void): void {
  const { target, done } = useContext(Target);
  const owner = useContext(Owner);
  useEffect(() => {
    if (!ready || !target?.rule || target.owner !== owner) return;
    start(target.rule);
    done();
  }, [ready, target, owner]); // eslint-disable-line react-hooks/exhaustive-deps
}

const TYPED = 'input, textarea, select, [contenteditable="true"]';
const FOCUSABLE = `${TYPED}, button, [tabindex]`;
const MARK = "hb-found-mark";
const MARK_MS = 2400;
const TRIES = 40;
const TRY_MS = 50;

/** Scrolls to a control, focuses it and marks it for a moment. */
export function showFound(box: HTMLElement): void {
  box.scrollIntoView?.({ block: "center" });
  (box.matches(FOCUSABLE) ? box : box.querySelector<HTMLElement>(TYPED) ?? box.querySelector<HTMLElement>(FOCUSABLE) ?? box).focus({ preventScroll: true });
  box.classList.add(MARK);
  setTimeout(() => box.classList.remove(MARK), MARK_MS);
}

/** Shows the first of `find`'s controls that comes on screen (a sub-tab or a window may still be opening); `after`
 * is told whether one did. Returns a stop. */
export function showWhenThere(find: () => HTMLElement | null, after: (found: boolean) => void): () => void {
  let tries = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const look = () => {
    const box = find();
    if (box) { showFound(box); after(true); return; }
    tries += 1;
    if (tries >= TRIES) after(false);
    else timer = setTimeout(look, TRY_MS);
  };
  timer = setTimeout(look, 0);
  return () => clearTimeout(timer);
}

/** The control of a field target: the field in its part or the element, else its stand-in. */
export function fieldOf(target: FindTarget): HTMLElement | null {
  const prefix = target.owner ? `c-${target.owner}-` : "";
  return document.getElementById(fieldDomId(`${prefix}${target.field}`)) ?? (target.orElse ?? []).reduce<HTMLElement | null>((found, selector) => found ?? document.querySelector<HTMLElement>(selector), null);
}
