import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockApi } from "../api/mock";
import { isApiError } from "../api/contract";
import { MAX_COINS, parseCoinAmount } from "../pages/equipment/CoinsDialog";
import { renderApp, seededId } from "./utils";

// GitHub #82 (suggested by Stephen S.): type a coin amount instead of clicking +1 / +10, then convert to gold.

async function openPurse() {
  const user = userEvent.setup();
  const api = new MockApi({ aiChunkDelayMs: 1 });
  const id = await seededId(api, "Seraphine");
  renderApp("/equipment", { api, openCharacterId: id });
  await user.click(await screen.findByRole("button", { name: /Manage coins/ }));
  const dialog = await screen.findByRole("dialog", { name: "Coin purse" });
  const box = (label: string) => within(dialog).getByRole("textbox", { name: `${label} coins` }) as HTMLInputElement;
  const coins = async () => (await api.getSnapshot({ characterId: id })).inventory.coins;
  return { user, api, id, dialog, box, coins };
}

describe("parseCoinAmount", () => {
  it("reads digits with thousands separators", () => {
    expect(parseCoinAmount("118")).toBe(118);
    expect(parseCoinAmount("1,000")).toBe(1000);
    expect(parseCoinAmount(" 1 000 ")).toBe(1000);
    expect(parseCoinAmount("0")).toBe(0);
  });

  it("refuses an empty or malformed amount and caps a huge one", () => {
    expect(parseCoinAmount("")).toBeNull();
    expect(parseCoinAmount(",")).toBeNull();
    expect(parseCoinAmount("-5")).toBeNull();
    expect(parseCoinAmount("1.5")).toBeNull();
    expect(parseCoinAmount("99999999999")).toBe(MAX_COINS);
  });
});

describe("coin purse: typed amounts (#82)", () => {
  it("typing 118 gold and pressing Enter sets the gold, the other coins stay", async () => {
    // Arrange
    const { user, box, coins } = await openPurse();
    const before = await coins();

    // Act
    await user.clear(box("Gold"));
    await user.type(box("Gold"), "118{Enter}");

    // Assert
    await waitFor(async () => expect((await coins()).gp).toBe(118));
    expect({ ...(await coins()), gp: before.gp }).toEqual(before);
    await waitFor(() => expect(box("Gold").value).toBe("118"));
  });

  it("1,000 copper is taken when the box loses focus, and Convert to gold exchanges it", async () => {
    // Arrange
    const { user, dialog, box, coins } = await openPurse();
    const gold = (await coins()).gp;

    // Act
    await user.clear(box("Copper"));
    await user.type(box("Copper"), "1,000");
    await user.tab();
    await waitFor(async () => expect((await coins()).cp).toBe(1000));
    await user.click(within(dialog).getByRole("button", { name: "Convert everything to gold (gp)" }));

    // Assert: 1,000 copper is 10 gold; nothing is lost.
    await waitFor(async () => expect(await coins()).toEqual({ cp: 0, sp: 0, ep: 0, gp: gold + 10, pp: 0 }));
  });

  it("letters are not typed, Escape puts the stored count back, and an empty box changes nothing", async () => {
    // Arrange
    const { user, box, coins } = await openPurse();
    const before = await coins();

    // Act + Assert: only digits and separators reach the box.
    await user.clear(box("Silver"));
    await user.type(box("Silver"), "4a2b");
    expect(box("Silver").value).toBe("42");
    await user.keyboard("{Escape}");
    expect(box("Silver").value).toBe(String(before.sp));
    expect(screen.getByRole("dialog", { name: "Coin purse" })).toBeTruthy();

    await user.clear(box("Platinum"));
    await user.tab();
    expect(box("Platinum").value).toBe(String(before.pp));
    expect(await coins()).toEqual(before);
  });

  it("the up and down arrows step the count by one, and the - / + buttons stay", async () => {
    // Arrange
    const { user, dialog, box, coins } = await openPurse();
    const gold = (await coins()).gp;

    // Act
    box("Gold").focus();
    await user.keyboard("{ArrowUp}");
    await waitFor(async () => expect((await coins()).gp).toBe(gold + 1));
    await user.click(within(dialog).getByRole("button", { name: "Remove 10 Gold" }));

    // Assert
    await waitFor(async () => expect((await coins()).gp).toBe(gold - 9));
  });

  it("the mock host refuses a negative or fractional amount, as the backend does", async () => {
    const api = new MockApi({ aiChunkDelayMs: 1 });
    const id = await seededId(api, "Seraphine");
    for (const amount of [-1, 1.5, MAX_COINS + 1]) {
      const err = await api.setCoins({ characterId: id, coin: "gp", amount }).catch((e: unknown) => e);
      expect(isApiError(err) && err.code).toBe("invalid_argument");
    }
  });
});
