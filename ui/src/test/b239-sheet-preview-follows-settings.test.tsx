import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { DEFAULT_SETTINGS } from "../api/mock/default-settings";
import { PREVIEW_TITLE } from "../pages/sheet/PhonePreview";
import { sheetDrawKey } from "../pages/sheet/drawKey";
import { renderApp, seededId } from "./utils";

// B-239 (real-app check 1.6): with auto-generate on, saving a new Theme (or any other setting the sheet draws) in
// Character sheet settings left the Sheet tab preview on the old look until Generate Preview was pressed. It now redraws
// once per save that changes what is drawn, and not for a save that changes nothing drawn.

/** Quiet time after which no more preview renders are expected (ms). */
const SETTLE_MS = 150;

afterEach(() => { vi.restoreAllMocks(); });

async function sheetPage(autoGenerate: boolean) {
  const api = new MockApi({ rng: () => 0.5 });
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, theme: "colour", autoGenerate } });
  const render = vi.spyOn(api, "renderSheet");
  const id = await seededId(api, "Brannoc");
  renderApp("/sheet", { api, openCharacterId: id });
  await screen.findByRole("button", { name: "Generate Preview" });
  if (autoGenerate) await screen.findByTitle(PREVIEW_TITLE);
  await settle(render);
  return { api, render };
}

/** Waits until no new preview has been asked for during SETTLE_MS. */
async function settle(render: { mock: { calls: unknown[] } }) {
  let seen = -1;
  while (seen !== render.mock.calls.length) {
    seen = render.mock.calls.length;
    await new Promise((r) => setTimeout(r, SETTLE_MS));
  }
}

async function saveSheetSettings(user: ReturnType<typeof userEvent.setup>, change: (dialog: HTMLElement) => Promise<void>) {
  await user.click(screen.getByRole("link", { name: "Character sheet settings" }));
  const dialog = await screen.findByRole("dialog", { name: "Application Settings" });
  await change(dialog);
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Application Settings" })).toBeNull());
}

describe("B-239 the Sheet tab preview follows the saved Character sheet settings", () => {
  it("redraws the preview once after a new Theme is saved, with auto-generate on", async () => {
    const user = userEvent.setup();
    const { api, render } = await sheetPage(true);
    const before = render.mock.calls.length;
    expect(before).toBeGreaterThan(0);

    await saveSheetSettings(user, async (dialog) => { await user.selectOptions(within(dialog).getByLabelText("THEME"), "dark"); });
    expect((await api.getSettings()).sheet.theme).toBe("dark");
    await waitFor(() => expect(render.mock.calls.length).toBe(before + 1));
    await settle(render);
    expect(render.mock.calls.length).toBe(before + 1);

    // And back again (the check saw Dark to Ink stay dark too).
    await saveSheetSettings(user, async (dialog) => { await user.selectOptions(within(dialog).getByLabelText("THEME"), "ink"); });
    await waitFor(() => expect(render.mock.calls.length).toBe(before + 2));
    await settle(render);
    expect(render.mock.calls.length).toBe(before + 2);
  });

  it("does not redraw for a save that changes nothing the sheet draws", async () => {
    const user = userEvent.setup();
    const { render } = await sheetPage(true);
    const before = render.mock.calls.length;
    await saveSheetSettings(user, async (dialog) => { await user.click(within(dialog).getByRole("checkbox", { name: /Open the sheet after saving/ })); });
    await settle(render);
    expect(render.mock.calls.length).toBe(before);
  });

  it("redraws once when the Sheet page's Classic switch changes the layout setting and the look together", async () => {
    const user = userEvent.setup();
    const { api, render } = await sheetPage(true);
    const before = render.mock.calls.length;
    await user.click(within(screen.getByRole("group", { name: "Layout and design" })).getByRole("switch", { name: "Classic" }));
    await waitFor(async () => expect((await api.getSettings()).sheet.layout).toBe("builtin:classic"));
    await waitFor(() => expect(render.mock.calls.length).toBe(before + 1));
    await settle(render);
    expect(render.mock.calls.length).toBe(before + 1);
  });

  it("leaves the preview to Generate Preview when auto-generate is off", async () => {
    const user = userEvent.setup();
    const { render } = await sheetPage(false);
    expect(render.mock.calls.length).toBe(0);
    await saveSheetSettings(user, async (dialog) => { await user.selectOptions(within(dialog).getByLabelText("THEME"), "dark"); });
    await settle(render);
    expect(render.mock.calls.length).toBe(0);
  });
});

describe("B-239 sheetDrawKey", () => {
  const base = DEFAULT_SETTINGS.sheet;

  it("changes with every setting the sheet draws", () => {
    const changed = {
      theme: "dark", paper: "a4", layout: "builtin:compact", artDefault: 70, edition: "2014", formFillable: !base.formFillable,
      swapAbilityPositions: !base.swapAbilityPositions, includeNonPreparedSpells: !base.includeNonPreparedSpells,
      cards: { ...base.cards, spell: !base.cards.spell }, cardsNewPage: { ...base.cardsNewPage, item: !base.cardsNewPage.item },
      legacySpellcastingPage: !base.legacySpellcastingPage, foldFeatureUpgrades: !base.foldFeatureUpgrades, classicReturn: "builtin:compact",
    } as const;
    for (const [k, v] of Object.entries(changed)) expect(sheetDrawKey({ ...base, [k]: v }), k).not.toBe(sheetDrawKey(base));
  });

  it("stays the same for the Sheet page's own switches", () => {
    expect(sheetDrawKey({ ...base, autoGenerate: !base.autoGenerate })).toBe(sheetDrawKey(base));
    expect(sheetDrawKey({ ...base, openAfterSave: !base.openAfterSave })).toBe(sheetDrawKey(base));
    expect(sheetDrawKey({ ...base })).toBe(sheetDrawKey(base));
  });
});
