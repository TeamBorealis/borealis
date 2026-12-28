import { type ReactNode, useId, useRef } from "react";
import type { HomebrewFieldSpec, HomebrewForm, HomebrewKindDescriptor, HomebrewProblem } from "../../../api/contract";
import { Button, Dialog, IconButton, NumericUpDown } from "../../../components";
import { PreservedList } from "../blocks/BlockDialog";
import { FieldView } from "../FieldView";
import { FindOwner } from "../find/target";
import { editionNote, holdsValue, otherEdition } from "../editions";
import { useDialogUndoKeys } from "../keymap";
import { childProblems, EXPANDED_SPELLS, inChildWindow, inOwnSection, levelOfChild, nameOf, OWN_SECTIONS, withChild, withChildLevel } from "./children";

/** What the class (or any parent) form lends its child editors: the form, its edits and the backend's child maker. */
export interface ChildEditing {
  form: HomebrewForm;
  /** Every kind (the child's descriptor). */
  kinds: readonly HomebrewKindDescriptor[];
  problems: readonly HomebrewProblem[];
  /** The form's edition (`dnd2014`, `dnd2024`; null = the pack's). */
  edition: string | null;
  /** One undoable edit of the form; `group` merges typing (spec 10.2). */
  edit: (next: (form: HomebrewForm) => HomebrewForm, group?: string | null) => void;
  /** Steps the draft back or forward (the keys inside a child's dialog). */
  undo: () => void;
  redo: () => void;
  /** There is an undone step to bring back. */
  canRedo: boolean;
  /** A new child through the backend (`homebrew_new_draft {parentId}`); `place` adjusts it and its entry in the same
   * undo step. `parentKey` makes it inside that child form of the draft (nested children: a variant's own feature).
   * Resolves with the child's key, null when it could not be made. */
  newChild: (kind: string, place?: (form: HomebrewForm, key: string) => HomebrewForm, parentKey?: string) => Promise<string | null>;
  /** Asks before the child `key` is removed when local characters use its saved element (the save deletes it, spec
   * 10.3); resolves true to go on. Absent: nothing to ask. */
  confirmRemove?: (key: string, name: string) => Promise<boolean>;
}

/** The editing of the child `childKey` of `editing`'s form, for the children it has itself (a background variant's own
 * feature, a racial trait's lineage options): its edits go into the parent's draft as one undo step each, its new
 * children are made inside it by the backend (`parentKey`). */
export function nestedEditing(editing: ChildEditing, childKey: string): ChildEditing | null {
  const index = editing.form.children.findIndex((c) => c.key === childKey);
  const child = editing.form.children[index];
  if (!child) return null;
  const inChild = (form: HomebrewForm, next: (c: HomebrewForm) => HomebrewForm): HomebrewForm => {
    const c = form.children.find((x) => x.key === childKey);
    return c ? withChild(form, childKey, next(c)) : form;
  };
  return {
    form: child,
    kinds: editing.kinds,
    problems: childProblems(editing.problems, index),
    edition: editing.edition,
    edit: (next, group) => editing.edit((form) => inChild(form, next), group),
    undo: editing.undo,
    redo: editing.redo,
    canRedo: editing.canRedo,
    newChild: (kind, place, parentKey) =>
      editing.newChild(kind, place ? (form, key) => inChild(form, (c) => place(c, key)) : undefined, parentKey ?? childKey),
    ...(editing.confirmRemove ? { confirmRemove: editing.confirmRemove } : {}),
  };
}

/** Removes the child `key` with `remove` after asking when characters use it (spec 10.3); resolves whether it went. */
export async function removeChecked(editing: ChildEditing, key: string, name: string, remove: () => void): Promise<boolean> {
  if (editing.confirmRemove && !(await editing.confirmRemove(key, name))) return false;
  remove();
  return true;
}

/** The kind of a parent's children of element type `type`. */
export function childKind(editing: ChildEditing, type: string | undefined): HomebrewKindDescriptor | undefined {
  const parent = editing.form.kind;
  return editing.kinds.find((k) => k.parentKinds.includes(parent) && (type === undefined || k.elementTypes.includes(type)));
}

/** Fields the child editor shows: its own children (a variant's feature, a trait's lineage options), the generated parts
 * only on the feature that has them, edition-limited ones for their edition or while they hold a value (shown with a
 * note, see `otherEdition`). A feature that casts has a list of its own, so it can't add spells to its class's. */
function shown(f: HomebrewFieldSpec, child: HomebrewForm, edition: string | null): boolean {
  if (f.expert || f.readOnly) return false;
  if (!inChildWindow(f) && f.section !== "Made by the class") return false;
  if (otherEdition(f, edition) && !holdsValue(f, child.fields[f.key])) return false;
  if (f.key === EXPANDED_SPELLS && child.fields.casts === true) return holdsValue(f, child.fields[f.key]);
  if (f.section === "Made by the class") {
    const v = child.fields[f.key];
    return Array.isArray(v) ? v.length > 0 : v === true || (typeof v === "string" && v.trim() !== "");
  }
  return true;
}

/**
 * A child element edited inside its parent (spec 4.5 Feature editor, 13.6 dialog): name, the level it is gained at (the
 * parent's grid), its generated parts, rule blocks (each can be gained again at other levels), description and sheet
 * text. Every change is one undoable edit of the parent's draft; Remove takes it off the parent. Ctrl+Z here steps back
 * as far as the form the dialog opened with, and redo brings back only what was undone here: never an edit of the
 * parent that is hidden behind it.
 */
export function ChildDialog({ editing, childKey, levelField, onRemove, onClose }: {
  editing: ChildEditing; childKey: string;
  /** The parent's levelled children field (the LEVELS grid), when the child has a level. */
  levelField?: string;
  onRemove: () => void; onClose: () => void;
}) {
  const body = useRef<HTMLDivElement>(null);
  const openedWith = useRef(editing.form);
  const undone = useRef(0);
  // typing here never joins a step of an earlier dialog, so the form it opened with is always a step of its own
  const typingId = useId();
  const steps = {
    undo: () => {
      if (editing.form === openedWith.current) return;
      undone.current += 1;
      editing.undo();
    },
    redo: () => {
      if (undone.current === 0) return;
      undone.current -= 1;
      editing.redo();
    },
  };
  useDialogUndoKeys(body, steps);
  const index = editing.form.children.findIndex((c) => c.key === childKey);
  const child = editing.form.children[index];
  if (!child) return null;
  const kind = editing.kinds.find((k) => k.id === child.kind);
  const problems = childProblems(editing.problems, index);
  const level = levelField ? levelOfChild(editing.form, levelField, childKey) ?? 1 : undefined;
  const set = (f: HomebrewFieldSpec, v: unknown, typing: boolean) => editing.edit((form) => {
    const c = form.children.find((x) => x.key === childKey);
    if (!c) return form;
    const next = f.control === "blocks" ? { ...c, blocks: v as HomebrewForm["blocks"] } : { ...c, fields: { ...c.fields, [f.key]: v } };
    return withChild(form, childKey, next);
  }, typing ? `child:${typingId}:${childKey}:${f.key}` : null);
  const fields = (kind?.fields ?? []).filter((f) => shown(f, child, editing.edition));
  const label = kind?.label ?? "Feature";
  // the child's own children (a variant's feature, a trait's lineage options) are made and edited inside it
  const inner = nestedEditing(editing, childKey) ?? undefined;
  const note = (f: HomebrewFieldSpec) => (otherEdition(f, editing.edition) ? editionNote(f) : undefined);
  const general = fields.filter((f) => f.tab === "general");
  const view = (f: HomebrewFieldSpec) => (
    <FieldView key={f.key} field={f} value={f.control === "blocks" ? child.blocks : child.fields[f.key]} problems={problems} kindId={child.kind} idPrefix={`c-${childKey}-`}
      childEditing={inner} note={note(f)} onChange={(v, typing) => set(f, v, typing)} />
  );
  // the keys need a keyboard: phones and tablets step back with these
  const undoButtons = (
    <div className="hb-dialog-undo">
      <IconButton icon="undo" label="Undo" variant="default" disabled={editing.form === openedWith.current} onClick={steps.undo} />
      <IconButton icon="redo" label="Redo" variant="default" disabled={undone.current === 0 || !editing.canRedo} onClick={steps.redo} />
    </div>
  );
  return (
    <Dialog title={`${label}: ${nameOf(child, `New ${label.toLowerCase()}`)}`} onClose={onClose} className="hb-child-dialog" wide
      footer={<>{undoButtons}<Button variant="danger" onClick={onRemove}>Remove from {nameOf(editing.form, "the class")}</Button><Button variant="primary" onClick={onClose}>Done</Button></>}>
      <FindOwner owner={childKey}><div className="hb-child-body" data-child={childKey} ref={body}>
        <div className="mg-grid two">
          {general.filter((f) => !inOwnSection(f)).map((f, i) => (
            <FieldViewWithLevel key={f.key} first={i === 0} level={level} onLevel={(n) => editing.edit((form) => withChildLevel(form, levelField!, childKey, n))}>
              {view(f)}
            </FieldViewWithLevel>
          ))}
        </div>
        {OWN_SECTIONS.filter((title) => general.some((f) => f.section === title)).map((title) => (
          <div key={title} className="hb-section">
            <h3 className="hb-section-title">{title}</h3>
            <div className="mg-grid two">{general.filter((f) => f.section === title).map(view)}</div>
          </div>
        ))}
        {(["rules", "description"] as const).map((tab) => (
          <div key={tab} className="hb-section">
            <div className="mg-grid two">
              {fields.filter((f) => f.tab === tab).map(view)}
            </div>
          </div>
        ))}
        <PreservedList parts={child.preserved} onRemove={(key) => editing.edit((form) => withChild(form, childKey, { ...child, preserved: child.preserved.filter((p) => p.key !== key) }))} />
      </div></FindOwner>
    </Dialog>
  );
}

/** The first general field (the name), then "Level gained" from the parent's grid. */
function FieldViewWithLevel({ first, level, onLevel, children }: { first: boolean; level: number | undefined; onLevel: (n: number) => void; children: ReactNode }) {
  if (!first || level === undefined) return <>{children}</>;
  return (
    <>
      {children}
      <div className="mg-f hb-field" data-field="levelGained">
        <label htmlFor="hb-child-level">Level gained</label>
        <span id="hb-child-level" className="hb-number"><NumericUpDown label="Level gained" value={level} min={1} max={20} onChange={onLevel} /></span>
      </div>
    </>
  );
}
