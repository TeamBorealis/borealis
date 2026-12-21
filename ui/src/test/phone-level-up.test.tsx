import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import { MockApi } from "../api/mock";
import { setPhoneForTests } from "../lib/phone";
import { renderApp, seededId } from "./utils";

// LiberTea (Discord #help; user decision 2026-12-21): on a phone, Level Up was hard to find (desktop has it on the quick
// bar; phones only in the hamburger, or as an alert once XP is reached). Phones now get a permanent Level Up button at the
// top of the Build tab, gold while a level is due (folding the old alert into it), and a Level Up row on the More tab. Both
// open the same Level Up, HP & Multiclassing flyout. Desktop is unchanged.

function asPhone() {
  document.documentElement.classList.add("phone");
  setPhoneForTests(true);
}

afterEach(() => {
  setPhoneForTests(false);
  document.documentElement.classList.remove("phone");
});

async function open(path: string, { due }: { due: boolean }) {
  const api = new MockApi();
  const id = await seededId(api, "Brannoc");
  if (due) await api.setXp({ characterId: id, xp: 2700 });
  renderApp(path, { api, openCharacterId: id });
  return { api, id, user: userEvent.setup() };
}

// The desktop quick bar stays in the DOM on phones (CSS hides it in the narrow shell), so look inside the page itself.
const page = () => within(document.getElementById("main")!);
const levelUpButton = () => page().findByRole("button", { name: /^Level Up/ });

async function expectLevelUpFlyout() {
  expect(await screen.findByText("Level up & multiclassing")).toBeTruthy();
}

describe("phone Level Up on the Build tab", () => {
  it("is always there, plain while no level is due, and opens the Level Up flow", async () => {
    asPhone();
    const { user } = await open("/builder/class", { due: false });
    const button = await levelUpButton();
    expect(button.className).toContain("bp-levelup-btn");
    expect(button.className).not.toContain("due");
    expect(within(button).queryByText("Level up available")).toBeNull();
    await user.click(button);
    await expectLevelUpFlyout();
  });

  it("turns gold when XP reaches the next level, in place of the alert", async () => {
    asPhone();
    const { user } = await open("/builder/race", { due: true });
    const button = await levelUpButton();
    await waitFor(() => expect(button.className).toContain("due"));
    expect(within(button).getByText("Level up available")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Open Level Up" })).toBeNull();
    await user.click(button);
    await expectLevelUpFlyout();
  });
});

describe("phone Level Up on the More tab", () => {
  it("opens the same Level Up flow, gold while a level is due", async () => {
    asPhone();
    const { user } = await open("/more", { due: true });
    const row = await levelUpButton();
    await waitFor(() => expect(row.className).toContain("due"));
    await user.click(row);
    await expectLevelUpFlyout();
  });

  it("is plain while no level is due", async () => {
    asPhone();
    await open("/more", { due: false });
    const row = await levelUpButton();
    expect(row.className).toContain("more-levelup");
    expect(row.className).not.toContain("due");
  });
});

describe("desktop keeps its Level Up entry points (U7)", () => {
  it("Build shows the alert, not the phone button; More has no Level Up row", async () => {
    const { user } = await open("/builder/race", { due: true });
    expect(await screen.findByRole("button", { name: "Open Level Up" })).toBeTruthy();
    expect(document.querySelector(".bp-levelup-btn")).toBeNull();
    await user.click(screen.getByRole("button", { name: "All screens" }));
    await screen.findByRole("list", { name: "More destinations" });
    expect(document.querySelector(".more-levelup")).toBeNull();
  });
});
