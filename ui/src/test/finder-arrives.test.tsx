import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG } from "../api/mock/homebrew-catalog";
import { MOCK_KIND_DESCRIPTORS } from "../api/mock/homebrew-kinds";
import { MockApi } from "../api/mock/MockApi";
import { buildPlaces } from "../pages/homebrew/find/places";
import { spotsIn, tabLabel } from "../pages/homebrew/find/where";
import { renderApp } from "./utils";
import "../pages/homebrew/PackWorkspace";

// Every field the creator's search offers in an element is on the sub-tab it names, under the id (or stand-in) the search
// goes to. The fields of a new element of each kind that players make.

const KINDS = MOCK_KIND_DESCRIPTORS;
const FIELDS = buildPlaces(KINDS, MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG).filter((p) => p.group === "field");

describe("the search's fields are where it says", () => {
  it.each(KINDS.filter((k) => k.group !== "child").map((k) => [k.id, k] as const))("%s", async (id, kind) => {
    const user = userEvent.setup();
    const api = new MockApi({ creatorEnabled: true });
    const pack = await api.homebrewCreatePack({ request: { name: "Ember Isles", code: "EMB", edition: "dnd2024" } });
    const view = await api.homebrewNewDraft({ packId: pack.id, kind: id });
    renderApp(`/homebrew/${pack.id}?draft=${view.draftId}`, { api });
    const editor = await screen.findByRole("region", { name: "Element editor" });
    const edition = view.form.fields.edition === "dnd2014" ? "dnd2014" : view.form.fields.edition === "dnd2024" ? "dnd2024" : null;
    const spots = FIELDS.flatMap((p) => spotsIn(kind, p, KINDS, edition, view.form).filter((s) => !s.part).map((s) => ({ p, s })));
    expect(spots.length).toBeGreaterThan(0);
    for (const tab of new Set(spots.map(({ s }) => s.tab))) {
      await user.click(within(editor).getByRole("tab", { name: new RegExp(`^${tabLabel(kind, tab)}$`, "i") }));
      const missing = () => spots.filter(({ p, s }) => s.tab === tab && !document.getElementById(`hb-f-${p.key}`) && !document.querySelector(`[data-field="${p.key}"]`)
        && !(tab === "spellcasting" && document.querySelector(".hb-caster-empty button, .hb-caster"))).map(({ p }) => p.id);
      await waitFor(() => expect(missing(), tab).toEqual([]));
    }
  });
});
