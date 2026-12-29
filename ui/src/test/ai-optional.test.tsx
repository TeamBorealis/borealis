import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { DEFAULT_SETTINGS } from "../api/mock/default-settings";
import { openSettingsTab, renderApp } from "./utils";

const AI_TEXT = /\bAI\b|Assistant|Codex|Claude|\bpair/i;
const mock = (extra: ConstructorParameters<typeof MockApi>[0] = {}) => new MockApi({ aiChunkDelayMs: 2, importStepMs: 1, rng: () => 0.5, ...extra });

async function openMenu(user: ReturnType<typeof userEvent.setup>, name: string): Promise<string[]> {
  await user.click(await screen.findByRole("menuitem", { name }));
  const items = within(await screen.findByRole("menu")).getAllByRole("menuitem").map((i) => i.textContent ?? "");
  await user.keyboard("{Escape}");
  return items;
}

/** How much later each settings read after the first is answered: the app-update watcher reads the settings first, the
 * SettingsProvider later in the same start-up (I0Ya0: 25 ms apart on an idle machine, more under load). */
const LATER_READ_MS = 150;

/** Resolves once every settings read the app started has been answered, settings coming `delayMs` late (a slow runner)
 * and each read after the first `LATER_READ_MS` later still. The first answer is not enough (I0Ya0): it is the
 * app-update watcher's, and a file dropped before the SettingsProvider's answer is routed as in a build without AI. */
function settingsRead(api: MockApi, delayMs = 0): Promise<void> {
  const getSettings = api.getSettings.bind(api);
  let answered!: () => void;
  const read = new Promise<void>((r) => { answered = r; });
  let started = 0;
  let pending = 0;
  Object.assign(api, {
    getSettings: async () => {
      const late = started++ > 0 ? LATER_READ_MS : 0;
      pending += 1;
      try {
        if (delayMs) await new Promise((r) => setTimeout(r, delayMs + late));
        return await getSettings();
      } finally {
        pending -= 1;
        if (pending === 0) answered();
      }
    },
  });
  return read;
}

function drop(files: File[]) {
  fireEvent.drop(window, { dataTransfer: { types: ["Files"], files } });
}

describe("AI is optional on desktop", () => {
  it("is off by default: no AI text, entries or redirects outside Settings", async () => {
    const user = userEvent.setup();
    renderApp("/characters", { api: mock({ aiSetup: { completed: false } }) });
    expect(await screen.findByRole("heading", { name: "Characters" })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(AI_TEXT);
    expect((await openMenu(user, "View")).join("|")).not.toMatch(AI_TEXT);
    expect((await openMenu(user, "Help")).join("|")).not.toMatch(AI_TEXT);
  });

  it("while off, Settings has no AI tab: only a link at the bottom of About opens it", async () => {
    const user = userEvent.setup();
    renderApp("/characters");
    await openSettingsTab(user, "About");
    const dialog = screen.getByRole("dialog", { name: "Application Settings" });
    const tabs = () => within(dialog).getAllByRole("tab").map((t) => t.textContent);
    expect(tabs()).not.toContain("AI assistant");
    await user.click(within(dialog).getByRole("button", { name: "AI assistant (optional)" }));
    expect(tabs()).toContain("AI assistant");
    // An unsaved switch stays reachable after looking at another tab.
    await user.click(within(dialog).getByRole("tab", { name: "General" }));
    expect(tabs()).toContain("AI assistant");
  });

  it("while on, Settings shows the AI tab and About has no link to it", async () => {
    const user = userEvent.setup();
    renderApp("/characters", { api: mock({ aiEnabled: true }) });
    await openSettingsTab(user, "About");
    const dialog = screen.getByRole("dialog", { name: "Application Settings" });
    expect(within(dialog).getByRole("tab", { name: "AI assistant" })).toBeTruthy();
    expect(within(dialog).queryByRole("button", { name: "AI assistant (optional)" })).toBeNull();
  });

  it("a build without the AI integration has no link in About", async () => {
    const user = userEvent.setup();
    renderApp("/characters", { api: mock({ mobile: true }) });
    await openSettingsTab(user, "About");
    expect(screen.getByRole("dialog", { name: "Application Settings" }).textContent).not.toMatch(AI_TEXT);
  });

  it("the Settings switch reveals the provider controls and every AI entry", async () => {
    const user = userEvent.setup();
    const { api } = renderApp("/characters");
    await openSettingsTab(user, "About");
    await user.click(screen.getByRole("button", { name: "AI assistant (optional)" }));
    const toggle = await screen.findByRole("checkbox", { name: "Enable AI assistant (optional)" }) as HTMLInputElement;
    expect(toggle.checked).toBe(false);
    expect(screen.getByText("Uses your own Claude or Codex command-line tool.")).toBeTruthy();
    expect(screen.queryByLabelText("AI PROVIDER")).toBeNull();
    expect(screen.queryByRole("button", { name: "AI setup…" })).toBeNull();
    await user.click(toggle);
    expect(await screen.findByLabelText("AI PROVIDER")).toBeTruthy();
    expect(screen.getByRole("button", { name: "AI setup…" })).toBeTruthy();
    // The switch waits for Save like every other field of the window.
    expect((await api.getSettings()).ai.enabled).toBe(false);
    await user.click(within(screen.getByRole("dialog", { name: "Application Settings" })).getByRole("button", { name: "Save" }));
    await waitFor(async () => expect((await api.getSettings()).ai.enabled).toBe(true));
    expect(await openMenu(user, "View")).toContain("AI Assistant");
    expect(await openMenu(user, "Help")).toContain("AI Setup");
    expect(screen.getByRole("link", { name: "Import content" }).getAttribute("href")).toBe("/import");
  });

  it.each(["/ai", "/setup/ai", "/import"])("%s redirects to the characters while AI is off", async (route) => {
    renderApp(route);
    expect(await screen.findByRole("heading", { name: "Characters" })).toBeTruthy();
  });

  it("a settings file written before the switch existed reads as off", async () => {
    const api = mock();
    const legacy = { ...DEFAULT_SETTINGS, ai: { provider: "claude", pairedHost: null, overridePath: null } } as unknown as typeof DEFAULT_SETTINGS;
    Object.assign(api, { getSettings: async () => legacy });
    renderApp("/ai", { api });
    expect(await screen.findByRole("heading", { name: "Characters" })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(AI_TEXT);
  });
});

describe("No AI on mobile", () => {
  it("shows no AI text anywhere, even if a settings file says AI is on", async () => {
    const user = userEvent.setup();
    renderApp("/characters", { api: mock({ mobile: true, aiEnabled: true }) });
    expect(await screen.findByRole("heading", { name: "Characters" })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(AI_TEXT);
    expect((await openMenu(user, "View")).join("|")).not.toMatch(AI_TEXT);
    expect((await openMenu(user, "Help")).join("|")).not.toMatch(AI_TEXT);
  });

  it("has no AI or Phones tab in Application Settings and cannot enable AI", async () => {
    const user = userEvent.setup();
    const api = mock({ mobile: true });
    renderApp("/characters", { api });
    await user.click(await screen.findByRole("menuitem", { name: "View" }));
    await user.click(await screen.findByRole("menuitem", { name: "Application Settings" }));
    const dialog = await screen.findByRole("dialog", { name: "Application Settings" });
    const tabs = within(dialog).getAllByRole("tab").map((t) => t.textContent);
    expect(tabs).toEqual(expect.arrayContaining(["Devices", "Content", "Search", "Saving"]));
    expect(tabs).not.toContain("AI assistant");
    expect(tabs).not.toContain("Phones");
    expect(dialog.textContent).not.toMatch(AI_TEXT);
    await api.saveSettings({ patch: { ai: { ...DEFAULT_SETTINGS.ai, enabled: true } } });
    expect((await api.getSettings()).ai.enabled).toBe(false);
  });

  it.each(["/ai", "/setup/ai", "/import"])("%s redirects to the characters", async (route) => {
    renderApp(route, { api: mock({ mobile: true, aiEnabled: true }) });
    expect(await screen.findByRole("heading", { name: "Characters" })).toBeTruthy();
  });

  it("lists no AI destination under More", async () => {
    renderApp("/more", { api: mock({ mobile: true }) });
    const list = await screen.findByRole("list", { name: "More destinations" });
    expect(list.textContent).not.toMatch(AI_TEXT);
    expect(within(list).queryByText("Import")).toBeNull();
    expect(within(list).getByText("Compendium")).toBeTruthy();
  });
});

describe("Import without AI", () => {
  /** How late the settings are read in the slow-runner case (ItXcI). */
  const SLOW_SETTINGS_MS = 300;
  /** How far past React's 5 ms time slice each scheduler task seems to run on the slow machine (I0Ya0). */
  const OVERRUN_MS = 6;
  const file = (name: string, text = "<x/>", type = "") => new File([text], name, { type });

  it("converts XML and .index together into one preview, without installing", async () => {
    const api = mock();
    const previewImportPack = vi.fn(async (_a: { request: { files?: { fileName: string }[] } }) => ({
      previewId: "p1", packName: "Homebrew", packId: "homebrew", fileCount: 2, converted: 4, skipped: 1, counts: [{ type: "Feat", count: 4 }],
      summary: { errors: 0, warnings: 0, infos: 0 }, diagnostics: [], diagnosticsTruncated: false, unresolved: [], unresolvedTotal: 0, conditions: [], conditionsTotal: 0, replacesExisting: false, books: [],
    }));
    const importPack = vi.fn();
    Object.assign(api, { previewImportPack, importPack });
    renderApp("/characters", { api });
    await screen.findByRole("heading", { name: "Characters" });
    drop([file("a.xml"), file("core.index")]);
    await waitFor(() => expect(previewImportPack).toHaveBeenCalledTimes(1));
    expect(previewImportPack.mock.calls[0]![0].request.files!.map((f) => f.fileName)).toEqual(["a.xml", "core.index"]);
    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();
    expect(importPack).not.toHaveBeenCalled();
    expect(screen.queryByRole("heading", { name: "Import" })).toBeNull();
  });

  it("sends .dnd5e to the character importer and .json by its content", async () => {
    const api = mock();
    const importCharacter = vi.fn(async () => ({ summary: { name: "Aldric" }, divergences: [], warnings: [] }));
    const previewImportPack = vi.fn(async () => ({
      previewId: "p2", packName: "p", packId: "p", fileCount: 1, converted: 1, skipped: 0, counts: [], summary: { errors: 0, warnings: 0, infos: 0 },
      diagnostics: [], diagnosticsTruncated: false, unresolved: [], unresolvedTotal: 0, conditions: [], conditionsTotal: 0, replacesExisting: false, books: [],
    }));
    Object.assign(api, { importCharacter, previewImportPack });
    renderApp("/characters", { api });
    await screen.findByRole("heading", { name: "Characters" });
    drop([file("hero.dnd5e"), file("hero.json", '{"format":"borealis-character","id":"c1","name":"Aldric"}'), file("p.json", '{"format":"borealis-content/1","elements":[]}')]);
    await waitFor(() => expect(importCharacter).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(previewImportPack).toHaveBeenCalledTimes(1));
  });

  it("gives a neutral message with no AI text for a PDF while AI is off", async () => {
    // Dropped once every settings read was answered (I0Ya0), so the app knows this build has the AI integration.
    const api = mock();
    const read = settingsRead(api, SLOW_SETTINGS_MS);
    renderApp("/characters", { api });
    await screen.findByRole("heading", { name: "Characters" });
    await act(async () => { await read; await new Promise((r) => setTimeout(r, 0)); });
    drop([file("sheet.pdf", "%PDF", "application/pdf")]);
    const msg = await screen.findByText(/sheet\.pdf cannot be imported here/);
    expect(msg.textContent).not.toMatch(AI_TEXT);
    expect(screen.queryByRole("heading", { name: "Import" })).toBeNull();
  });

  it("uses a file picker for the + button", async () => {
    renderApp("/characters");
    const fab = await screen.findByRole("button", { name: "Import content" });
    expect(fab).toBeTruthy();
    expect(screen.getByLabelText("Choose files to import").getAttribute("accept")).toContain(".dnd5e");
  });

  it("gives a neutral message with no AI text on mobile", async () => {
    renderApp("/characters", { api: mock({ mobile: true }) });
    await screen.findByRole("heading", { name: "Characters" });
    drop([file("scan.png", "x", "image/png")]);
    const msg = await screen.findByText(/scan\.png cannot be imported here/);
    expect(msg.textContent).not.toMatch(AI_TEXT);
  });

  it("with AI on, other files still go to the AI import page", async () => {
    // ItXcI: on a slow runner the Characters page shows before the settings are read, and a file dropped then gets the
    // neutral message (AI counts as off until then, by design). The settings come late here on purpose, so the test
    // drops only once the AI "+" (a link to the import page, a file picker button while AI is off) shows they were read.
    const api = mock({ aiEnabled: true });
    void settingsRead(api, SLOW_SETTINGS_MS);
    renderApp("/characters", { api });
    await screen.findByRole("heading", { name: "Characters" });
    expect((await screen.findByRole("link", { name: "Import content" })).getAttribute("href")).toBe("/import");
    drop([file("notes.txt", "a class", "text/plain")]);
    expect(await screen.findByRole("heading", { name: "Import" })).toBeTruthy();
  });

  it("with AI on, a file dropped the moment the AI \"+\" shows goes to the AI import page, on a slow machine", async () => {
    // I0Ya0: React runs a render's effects in a later task when the render overran its time slice (a loaded machine). The
    // AI "+" then showed (the settings read) while the window's drop listener was still the one of the render before
    // (AI off), and a file dropped then got the neutral message. Here every scheduler slice overruns (the clock runs
    // fast), and the file is dropped as the "+" link is added to the page, before anything else runs.
    const clock = performance.now.bind(performance);
    let ahead = 0;
    const slow = vi.spyOn(performance, "now").mockImplementation(() => clock() + (ahead += OVERRUN_MS));
    try {
      const api = mock({ aiEnabled: true });
      void settingsRead(api, SLOW_SETTINGS_MS);
      const dropped = new Promise<void>((resolve) => {
        const seen = new MutationObserver(() => {
          if (!document.querySelector('a.fab-import[href="/import"]')) return;
          seen.disconnect();
          drop([file("notes.txt", "a class", "text/plain")]);
          resolve();
        });
        seen.observe(document.body, { childList: true, subtree: true });
      });
      renderApp("/characters", { api });
      await dropped;
      expect(await screen.findByRole("heading", { name: "Import" })).toBeTruthy();
      expect(screen.queryByText(/notes\.txt cannot be imported/)).toBeNull();
    } finally {
      slow.mockRestore();
    }
  });
});
