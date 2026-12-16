import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import type { SheetTheme } from "../api/types/settings";
import { DARK_INK_NOTE, THEME_HELP } from "../pages/settings/SheetTab";
import { renderApp, seededId } from "./utils";

// S17 (suggested by Xelial): the Dark sheet theme. A dark page with light ink for reading on screen; printing is allowed,
// and Settings and the Sheet page (where the sheet is saved) say in one line that dark pages use a lot of ink.

const EDITOR_LOAD_MS = 20_000;

async function openAppSettings(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("menuitem", { name: "View" }));
  await user.click(await screen.findByRole("menuitem", { name: "Application Settings" }));
  return screen.findByRole("dialog", { name: "Application Settings" });
}

async function apiWith(theme: SheetTheme) {
  const api = new MockApi({ rng: () => 0.5 });
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, theme, autoGenerate: false } });
  return api;
}

describe("S17 Dark sheet theme: settings", () => {
  it("offers Dark under THEME with help for the selected theme and the ink note, and saves it as dark", async () => {
    const user = userEvent.setup();
    const { api } = renderApp("/characters");
    const dialog = await openAppSettings(user);
    await user.click(within(dialog).getByRole("tab", { name: "Character sheet" }));
    const theme = within(dialog).getByLabelText("THEME") as HTMLSelectElement;
    expect([...theme.options].map((o) => o.textContent)).toEqual(["Colour", "Ink", "Dark"]);
    expect(within(dialog).getByText(THEME_HELP.colour)).toBeTruthy();
    expect(within(dialog).queryByText(DARK_INK_NOTE)).toBeNull();

    await user.selectOptions(theme, "dark");
    expect(within(dialog).getByText(THEME_HELP.dark)).toBeTruthy();
    expect(within(dialog).getByText(DARK_INK_NOTE)).toBeTruthy();
    expect(within(dialog).queryByText(THEME_HELP.colour)).toBeNull();

    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Application Settings" })).toBeNull());
    expect((await api.getSettings()).sheet.theme).toBe("dark");
  });

  it("drops the ink note again when another theme is chosen", async () => {
    const user = userEvent.setup();
    renderApp("/characters", { api: await apiWith("dark") });
    const dialog = await openAppSettings(user);
    await user.click(within(dialog).getByRole("tab", { name: "Character sheet" }));
    const theme = within(dialog).getByLabelText("THEME") as HTMLSelectElement;
    expect(theme.value).toBe("dark");
    expect(within(dialog).getByText(DARK_INK_NOTE)).toBeTruthy();
    await user.selectOptions(theme, "ink");
    expect(within(dialog).getByText(THEME_HELP.ink)).toBeTruthy();
    expect(within(dialog).queryByText(DARK_INK_NOTE)).toBeNull();
  });

  it("has help text for every theme", () => {
    for (const t of ["colour", "ink", "dark"] as SheetTheme[]) expect(THEME_HELP[t]).toMatch(/\w/);
  });
});

describe("S17 Dark sheet theme: the Sheet page and the editor", () => {
  it("the Sheet page shows the ink note beside Save Character Sheet only for Dark, and never blocks saving", async () => {
    for (const theme of ["dark", "colour"] as SheetTheme[]) {
      const api = await apiWith(theme);
      const id = await seededId(api, "Brannoc");
      const { unmount } = renderApp("/sheet", { api, openCharacterId: id });
      const save = await screen.findByRole("button", { name: "Save Character Sheet" });
      expect((save as HTMLButtonElement).disabled).toBe(false);
      if (theme === "dark") expect(screen.getByText(DARK_INK_NOTE)).toBeTruthy();
      else expect(screen.queryByText(DARK_INK_NOTE)).toBeNull();
      unmount();
    }
  });

  it("the editor previews the dark page (no ink look) and marks its pages dark; the ink-saving look switches it off", async () => {
    const api = await apiWith("dark");
    const compose = vi.spyOn(api, "composePreview");
    const id = await seededId(api, "Brannoc");
    renderApp("/sheet", { api, openCharacterId: id });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Edit layout" }));
    await screen.findByRole("complementary", { name: "Layout editor" }, { timeout: EDITOR_LOAD_MS });
    await screen.findByRole("group", { name: /^Vitals, column 5, row 6/ }, { timeout: EDITOR_LOAD_MS });
    await waitFor(() => expect(compose).toHaveBeenCalled());
    expect(compose.mock.calls.at(-1)![0].ink).toBe(false);
    expect(document.querySelector(".le-stage.dark .le-page")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Layout menu" }));
    await user.click(within(screen.getByRole("menu", { name: "Layout menu" })).getByRole("menuitemcheckbox", { name: "Ink-saving look" }));
    await waitFor(() => expect(compose.mock.calls.at(-1)![0].ink).toBe(true));
    await waitFor(() => expect(document.querySelector(".le-stage.dark")).toBeNull());
  }, 60_000);
});
