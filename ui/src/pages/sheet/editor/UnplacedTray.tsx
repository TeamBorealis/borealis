import type { UnplacedBlockInfo } from "../../../api/contract";

/** Blocks an imported file placed against the grid rules (§10): listed here until placed or the layout is left. */
export function UnplacedTray({ items, name, onPlace }: { items: UnplacedBlockInfo[]; name(kind: string): string; onPlace(i: number): void }) {
  return (
    <section className="le-unplaced" aria-label="Unplaced blocks">
      <h3>Unplaced blocks</h3>
      <p className="le-help">These blocks broke the grid rules in the imported file. Place each in the first free space of its page.</p>
      <ul>
        {items.map((u, i) => (
          <li key={`${u.page}-${u.block.id}`}>
            <span>{name(u.block.kind)} <span className="le-muted">(page {u.page + 1}, {u.block.w} × {u.block.h})</span></span>
            <button type="button" className="le-btn" onClick={() => onPlace(i)}>Place</button>
          </li>
        ))}
      </ul>
    </section>
  );
}
