import { describe, expect, it } from "vitest";
import { PANEL_MARGIN_PX, placeMore, shiftAcross, visibleAcross, visibleRoom } from "./morePlacement";

// The sheet-layouts tutorial: More opened from Attacks at the bottom of page 1 ran past the window's bottom edge and cut off
// "When empty". Every placement keeps the whole panel inside the visible room.
const inside = (top: number, height: number, room: { top: number; bottom: number }) => {
  const p = placeMore(top, height, room);
  const shown = p.maxHeight ?? height;
  return { ...p, top: top - p.lift, bottom: top - p.lift + shown };
};

describe("where More opens", () => {
  const room = { top: 160, bottom: 990 };

  it("stays where it opens when it fits", () => {
    expect(placeMore(300, 400, room)).toEqual({ lift: 0, maxHeight: null });
  });

  it("moves up to end above the bottom edge (the tutorial's Attacks block at the foot of the page)", () => {
    const p = inside(568, 450, room);
    expect(p.maxHeight).toBeNull();
    expect(p.bottom).toBe(room.bottom - PANEL_MARGIN_PX);
    expect(p.top).toBeGreaterThanOrEqual(room.top + PANEL_MARGIN_PX);
  });

  it("scrolls inside when it is taller than the room, never above the top edge", () => {
    const p = inside(900, 1200, room);
    expect(p.maxHeight).toBe(room.bottom - room.top - 2 * PANEL_MARGIN_PX);
    expect(p.top).toBe(room.top + PANEL_MARGIN_PX);
    expect(p.bottom).toBe(room.bottom - PANEL_MARGIN_PX);
  });

  it("never moves up past the room's top when it opens near it", () => {
    const p = inside(170, 900, room);
    expect(p.top).toBeGreaterThanOrEqual(room.top + PANEL_MARGIN_PX - 2);
    expect(p.bottom).toBeLessThanOrEqual(room.bottom - PANEL_MARGIN_PX);
  });

  it("for every opening point and height the panel stays in the room", () => {
    for (let top = room.top; top < room.bottom; top += 37) {
      for (let height = 40; height < 1400; height += 53) {
        const p = inside(top, height, room);
        expect(p.lift).toBeGreaterThanOrEqual(0);
        expect(p.bottom, `top ${top} height ${height}`).toBeLessThanOrEqual(room.bottom - PANEL_MARGIN_PX + 1e-9);
      }
    }
  });

  it("the room is the pane cut to the window", () => {
    expect(visibleRoom({ top: 120, bottom: 1100 }, 990)).toEqual({ top: 120, bottom: 990 });
    expect(visibleRoom({ top: -40, bottom: 600 }, 990)).toEqual({ top: 0, bottom: 600 });
  });
});

// Sheet-layouts tutorial, run 5: More opened from Attacks in the bottom-right slot of page 1 ran under the page rail, whose
// numbers and thumbnails cut off "4 continue on page 2 at 7.4 pt", the sizes, Shrink to fit and Hide.
describe("More across the pane", () => {
  const pane = { left: 800, right: 1830 };

  it("the room ends where the page rail starts, and at the scrollbar and the window", () => {
    expect(visibleAcross(pane, 1815, 1760, 1920)).toEqual({ left: 800, right: 1760 });
    expect(visibleAcross(pane, 1815, null, 1920)).toEqual({ left: 800, right: 1815 });
    expect(visibleAcross({ left: -20, right: 1830 }, 1830, null, 1500)).toEqual({ left: 0, right: 1500 });
  });

  it("moves left to end before the rail (the tutorial's Attacks panel)", () => {
    const room = visibleAcross(pane, 1815, 1760, 1920);
    const left = 1438;
    const width = 367;
    const shift = shiftAcross(left, width, room);
    expect(left - shift + width).toBe(room.right - PANEL_MARGIN_PX);
    expect(left - shift).toBeGreaterThanOrEqual(room.left + PANEL_MARGIN_PX);
  });

  it("stays where it opens when it ends before the rail", () => {
    expect(shiftAcross(1000, 298, { left: 800, right: 1760 })).toBe(0);
  });

  it("never moves past the pane's left edge; a pane narrower than the panel leaves it reaching over the rail", () => {
    const room = { left: 800, right: 1000 };
    const shift = shiftAcross(900, 298, room);
    expect(900 - shift).toBe(room.left + PANEL_MARGIN_PX);
    expect(900 - shift + 298).toBeGreaterThan(room.right);
  });

  it("for every opening point the panel ends before the rail when the room is wide enough", () => {
    const room = { left: 800, right: 1760 };
    for (let left = room.left + PANEL_MARGIN_PX; left < room.right; left += 23) {
      const shift = shiftAcross(left, 298, room);
      expect(shift).toBeGreaterThanOrEqual(0);
      expect(left - shift + 298, `left ${left}`).toBeLessThanOrEqual(room.right - PANEL_MARGIN_PX + 1e-9);
      expect(left - shift).toBeGreaterThanOrEqual(room.left + PANEL_MARGIN_PX);
    }
  });
});
