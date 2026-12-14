/**
 * A menu in the app's menu look (`.aur-menu-panel`, as FILE / VIEW / HELP): menuitem, menuitemcheckbox and menuitemradio
 * items, separators and one level of submenus (§15: arrows move, Home / End, Enter or Space runs, Right opens a submenu,
 * Left or Escape closes it, Tab or a click outside closes the menu).
 */
import { type CSSProperties, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { Icon } from "../../../components/Icon";

export interface MenuItem {
  id: string;
  label: string;
  shortcut?: string;
  disabled?: boolean;
  role?: "menuitem" | "menuitemcheckbox" | "menuitemradio";
  checked?: boolean;
  submenu?: MenuEntry[];
  onSelect?(): void;
}

export interface MenuSeparator {
  id: string;
  separator: true;
}

export type MenuEntry = MenuItem | MenuSeparator;

const isSeparator = (e: MenuEntry): e is MenuSeparator => "separator" in e;

export interface PopupMenuProps {
  label: string;
  entries: MenuEntry[];
  /** Escape, Tab or a click outside: close this menu (the caller puts the focus back). */
  onClose(): void;
  /** An item ran: close every level. Defaults to onClose. */
  onDone?(): void;
  id?: string;
  className?: string;
  style?: CSSProperties;
  /** A submenu: no outside-click handling of its own (its parent has it). */
  nested?: boolean;
}

const NAV_KEYS: Record<string, (at: number, n: number) => number> = {
  ArrowDown: (at, n) => (at + 1) % n,
  ArrowUp: (at, n) => (at - 1 + n) % n,
  Home: () => 0,
  End: (_, n) => n - 1,
};

export function PopupMenu({ id, label, entries, onClose, onDone = onClose, className = "", style, nested }: PopupMenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [sub, setSub] = useState<string | null>(null);
  /** This level's enabled items (not a submenu's). */
  const items = (): HTMLButtonElement[] => [...(ref.current?.children ?? [])]
    .map((row) => row.firstElementChild)
    .filter((b): b is HTMLButtonElement => b instanceof HTMLButtonElement && !b.disabled);

  useEffect(() => {
    const own = items();
    const first = own.find((b) => b.getAttribute("aria-checked") === "true") ?? own[0];
    first?.focus();
    if (nested) return;
    // A press on the button that opened the menu (aria-expanded) is left to that button, which toggles it.
    const away = (e: MouseEvent) => {
      const t = e.target as Element | null;
      if (!ref.current?.contains(t) && !t?.closest?.("[aria-expanded=true]")) onClose();
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
    // Focus once, on open.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const focusItem = (id: string) => requestAnimationFrame(() => items().find((el) => el.dataset.item === id)?.focus());

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const nav = NAV_KEYS[e.key];
    const list = items();
    const at = list.indexOf(document.activeElement as HTMLButtonElement);
    const current = entries.find((x) => !isSeparator(x) && x.id === (document.activeElement as HTMLElement | null)?.dataset.item) as MenuItem | undefined;
    if (nav && list.length) list[nav(at, list.length)]?.focus();
    else if (e.key === "ArrowRight" && current?.submenu) setSub(current.id);
    else if (e.key === "Escape" || (nested && e.key === "ArrowLeft")) onClose();
    else if (e.key === "Tab") { onDone(); return; }
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <div ref={ref} id={id} className={`aur-menu-panel le-menu ${className}`} style={style} role="menu" aria-label={label} onKeyDown={onKey}>
      {entries.map((entry) => {
        if (isSeparator(entry)) return <div key={entry.id} role="separator" className="aur-menu-sep" />;
        const role = entry.role ?? "menuitem";
        const checkable = role !== "menuitem";
        return (
          <div key={entry.id} className="le-menu-row">
            <button
              type="button"
              role={role}
              data-item={entry.id}
              tabIndex={-1}
              className="aur-menu-item"
              disabled={entry.disabled}
              aria-checked={checkable ? !!entry.checked : undefined}
              aria-expanded={entry.submenu ? sub === entry.id : undefined}
              onClick={() => {
                if (entry.submenu) { setSub(sub === entry.id ? null : entry.id); return; }
                onDone();
                entry.onSelect?.();
              }}
            >
              <span className="aur-menu-icon">{checkable && entry.checked ? <Icon name="check" /> : null}</span>
              <span className="aur-menu-label">{entry.label}</span>
              {entry.shortcut && <span className="aur-menu-gesture" aria-hidden="true">{entry.shortcut}</span>}
              {entry.submenu && <span className="aur-menu-gesture" aria-hidden="true">›</span>}
            </button>
            {entry.submenu && sub === entry.id && (
              <PopupMenu label={entry.label} entries={entry.submenu} nested className="le-submenu"
                onClose={() => { setSub(null); focusItem(entry.id); }} onDone={onDone} />
            )}
          </div>
        );
      })}
    </div>
  );
}
