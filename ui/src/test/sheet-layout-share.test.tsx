import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { setPhoneForTests, setPhoneOsForTests } from "../lib/phone";
import { SHARE_LAYOUT_LABEL } from "../pages/sheet/LayoutDesignScreen";
import { renderApp, seededId } from "./utils";

// #87 phones (§10, §12; user, 2026-12-13): "Share layout" on the Layout & design screen sends the picked layout as
// `<name>.sheet-layout.json` through the system share sheet, as the sheet preview's Share sends the PDF: Android opens it
// from the backend; iOS hands the bytes, fetched before the tap, to the web view's share sheet. Built-ins share as they
// are (desktop Export does the same), so the button is never disabled for them. The result is announced in the screen.

function asPhone(os: "ios" | "android") {
  document.documentElement.classList.add("phone");
  setPhoneForTests(true);
  setPhoneOsForTests(os);
}

afterEach(() => {
  setPhoneForTests(false);
  setPhoneOsForTests(null);
  document.documentElement.classList.remove("phone");
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, "share");
  Reflect.deleteProperty(navigator, "canShare");
});

async function openScreen(api: MockApi) {
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, autoGenerate: false } });
  const id = await seededId(api, "Brannoc");
  renderApp("/sheet", { api, openCharacterId: id });
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /Layout & design/ }));
  const dlg = await screen.findByRole("dialog", { name: "Layout & design" });
  await within(dlg).findByRole("radio", { name: /^Compact/ });
  return { id, user, dlg };
}

/** jsdom's File has no `text()`. */
const readText = (f: File) => new Promise<string>((done) => { const r = new FileReader(); r.onload = () => done(String(r.result)); r.readAsText(f); });

const newApi = () => new MockApi({ rng: () => 0.5, sheetLayouts: true, mobile: true });
const shareButton = (dlg: HTMLElement) => within(dlg).getByRole("button", { name: SHARE_LAYOUT_LABEL }) as HTMLButtonElement;

describe("#87 phone Share layout", () => {
  it("on Android opens the share sheet from the backend with the picked layout and says so", async () => {
    asPhone("android");
    const api = newApi();
    const share = vi.spyOn(api, "shareLayout").mockResolvedValue({ fileName: "Compact (one page).sheet-layout.json", shared: true, mime: "application/json", dataBase64: null });
    const { id, user, dlg } = await openScreen(api);
    await user.click(within(dlg).getByRole("radio", { name: /^Compact/ }));
    await user.click(shareButton(dlg));
    await waitFor(() => expect(share).toHaveBeenCalledWith({ layoutId: "builtin:compact", characterId: id }));
    expect(await within(dlg).findByText("Opened the share sheet for Compact (one page).sheet-layout.json.")).toBeTruthy();
    expect(within(dlg).getByText(/Opened the share sheet/).getAttribute("role")).toBe("status");
  });

  it("is disabled while the Android share sheet is opening", async () => {
    asPhone("android");
    const api = newApi();
    let done: (v: Awaited<ReturnType<MockApi["shareLayout"]>>) => void = () => undefined;
    vi.spyOn(api, "shareLayout").mockReturnValue(new Promise((r) => { done = r; }));
    const { user, dlg } = await openScreen(api);
    await user.click(shareButton(dlg));
    await waitFor(() => expect(shareButton(dlg).disabled).toBe(true));
    done({ fileName: "Borealis.sheet-layout.json", shared: true, mime: "application/json", dataBase64: null });
    await waitFor(() => expect(shareButton(dlg).disabled).toBe(false));
  });

  it("on iOS hands the file, fetched before the tap, to the web view's share sheet within the tap", async () => {
    asPhone("ios");
    const shared: File[] = [];
    Object.defineProperty(navigator, "canShare", { configurable: true, value: () => true });
    Object.defineProperty(navigator, "share", { configurable: true, value: (d: { files: File[] }) => { shared.push(...d.files); return Promise.resolve(); } });
    const api = newApi();
    const fetchShare = vi.spyOn(api, "shareLayout");
    const { id, user, dlg } = await openScreen(api);
    await user.click(within(dlg).getByRole("radio", { name: /^Classic/ }));
    await waitFor(() => expect(fetchShare).toHaveBeenLastCalledWith({ layoutId: "builtin:classic", characterId: id }));
    await waitFor(() => expect(shareButton(dlg).disabled).toBe(false));
    const calls = fetchShare.mock.calls.length;
    await user.click(shareButton(dlg));
    await waitFor(() => expect(shared).toHaveLength(1));
    expect(fetchShare.mock.calls.length).toBe(calls);
    expect(shared[0]!.name).toBe("Classic.sheet-layout.json");
    expect(shared[0]!.type).toBe("application/json");
    const layout = JSON.parse(await readText(shared[0]!)) as { id: string; name: string };
    expect(layout).toMatchObject({ id: "builtin:classic", name: "Classic" });
    expect(await within(dlg).findByText("Shared Classic.sheet-layout.json.")).toBeTruthy();
  });

  it("says nothing when the iOS share sheet is cancelled, and reports a failure as an alert", async () => {
    asPhone("ios");
    Object.defineProperty(navigator, "canShare", { configurable: true, value: () => true });
    Object.defineProperty(navigator, "share", { configurable: true, value: () => Promise.reject(Object.assign(new Error("x"), { name: "AbortError" })) });
    const api = newApi();
    const { user, dlg } = await openScreen(api);
    await waitFor(() => expect(shareButton(dlg).disabled).toBe(false));
    await user.click(shareButton(dlg));
    await new Promise((r) => setTimeout(r, 50));
    expect(within(dlg).queryByText(/^Shared /)).toBeNull();

    Object.defineProperty(navigator, "share", { configurable: true, value: () => Promise.reject(new Error("The share sheet broke.")) });
    await user.click(shareButton(dlg));
    const alert = await within(dlg).findByText("The share sheet broke.");
    expect(alert.getAttribute("role")).toBe("alert");
  });

  it("shares a user layout under its own name", async () => {
    asPhone("android");
    const api = newApi();
    const base = await api.readLayout({ layoutId: "builtin:blank" });
    const mine = (await api.saveLayout({ layout: { ...base, name: "Table Night" }, saveAs: true })).layout;
    const r = await api.shareLayout({ layoutId: mine.id });
    expect(r.fileName).toBe("Table Night.sheet-layout.json");
    expect(r.mime).toBe("application/json");
    const layout = JSON.parse(decodeURIComponent(escape(atob(r.dataBase64 ?? "")))) as { id: string };
    expect(layout.id).toBe(mine.id);
  });
});
