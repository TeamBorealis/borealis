import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { renderApp, seededId } from "./utils";

// Portraits gallery (reported by rando on Discord): an image added with Browse can be removed from the gallery again.
const KEY = "borealis.portraits";
const GALLERY = { name: "Portraits gallery" } as const;
type User = ReturnType<typeof userEvent.setup>;

const png = (name: string, byte: number) => new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10, byte])], name, { type: "image/png" });
const stored = (): string[] => JSON.parse(localStorage.getItem(KEY) ?? "[]") as string[];

async function openGallery(user: User) {
  const api = new MockApi({ aiChunkDelayMs: 1, rng: () => 0.5 });
  const id = await seededId(api, "Seraphine");
  renderApp("/builder", { api, openCharacterId: id });
  await user.click(await screen.findByRole("button", { name: "Open portraits" }));
  return { api, id, gallery: await screen.findByRole("dialog", GALLERY) };
}

/** Browse two images: the newest is Portrait 1. */
async function addTwo(user: User, gallery: HTMLElement) {
  await user.upload(within(gallery).getByLabelText("Add a portrait image"), png("a.png", 1));
  await user.upload(within(gallery).getByLabelText("Add a portrait image"), png("b.png", 2));
  await within(gallery).findByRole("button", { name: "Portrait 2" });
}

/** In-memory Web Storage: newer Node runtimes shadow jsdom's localStorage with an unconfigured one under Vitest. */
function memoryStorage(): Storage {
  const m = new Map<string, string>();
  return {
    get length() { return m.size; },
    clear: () => m.clear(),
    getItem: (k) => m.get(k) ?? null,
    key: (i) => [...m.keys()][i] ?? null,
    removeItem: (k) => { m.delete(k); },
    setItem: (k, v) => { m.set(k, String(v)); },
  };
}

beforeEach(() => { vi.stubGlobal("localStorage", memoryStorage()); });
afterEach(() => { vi.unstubAllGlobals(); });

describe("portraits gallery: remove an image you added", () => {
  it("the picked image's remove button takes it out of the gallery and off this device", async () => {
    // Arrange
    const user = userEvent.setup();
    const { gallery } = await openGallery(user);
    await addTwo(user, gallery);
    const [newest, older] = stored();

    // Act: the newest image is picked after Browse.
    await user.click(within(gallery).getByRole("button", { name: "Remove portrait 1 from the gallery" }));

    // Assert
    expect(stored()).toEqual([older]);
    expect(within(gallery).queryByRole("button", { name: "Portrait 2" })).toBeNull();
    expect(within(gallery).getByRole("status").textContent).toContain("Portrait removed from the gallery.");
    expect(newest).not.toBe(older);
  });

  it("only the picked tile shows a remove button", async () => {
    const user = userEvent.setup();
    const { gallery } = await openGallery(user);
    await addTwo(user, gallery);
    expect(within(gallery).getAllByRole("button", { name: /^Remove portrait/ })).toHaveLength(1);
    await user.click(within(gallery).getByRole("button", { name: "Portrait 2" }));
    expect(within(gallery).getAllByRole("button", { name: /^Remove portrait/ }).map((b) => b.getAttribute("aria-label"))).toEqual(["Remove portrait 2 from the gallery"]);
  });

  it("Undo puts the image back where it was, picked", async () => {
    // Arrange
    const user = userEvent.setup();
    const { gallery } = await openGallery(user);
    await addTwo(user, gallery);
    const before = stored();
    await user.click(within(gallery).getByRole("button", { name: "Portrait 2" }));
    await user.click(within(gallery).getByRole("button", { name: "Remove portrait 2 from the gallery" }));

    // Act
    await user.click(within(gallery).getByRole("button", { name: "Undo" }));

    // Assert
    expect(stored()).toEqual(before);
    expect(within(gallery).getByRole("button", { name: "Portrait 2" }).getAttribute("aria-pressed")).toBe("true");
    expect(within(gallery).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("Delete on a focused tile removes it too", async () => {
    const user = userEvent.setup();
    const { gallery } = await openGallery(user);
    await addTwo(user, gallery);
    within(gallery).getByRole("button", { name: "Portrait 2" }).focus();
    await user.keyboard("{Delete}");
    expect(stored()).toHaveLength(1);
    expect(within(gallery).queryByRole("button", { name: "Portrait 2" })).toBeNull();
  });

  it("removing the character's own portrait from the gallery leaves the character's portrait alone", async () => {
    // Arrange: an added image becomes the portrait, then the gallery is opened again.
    const user = userEvent.setup();
    const { api, id, gallery } = await openGallery(user);
    await user.upload(within(gallery).getByLabelText("Add a portrait image"), png("a.png", 1));
    await user.click(within(gallery).getByRole("button", { name: "Select portrait" }));
    await waitFor(() => expect(screen.queryByRole("dialog", GALLERY)).toBeNull());
    const portrait = (await api.getSnapshot({ characterId: id })).portrait;
    await user.click(await screen.findByRole("button", { name: "Open portraits" }));
    const again = await screen.findByRole("dialog", GALLERY);

    // Act
    await user.click(within(again).getByRole("button", { name: "Remove portrait 1 from the gallery" }));

    // Assert
    expect(stored()).toEqual([]);
    expect((await api.getSnapshot({ characterId: id })).portrait).toBe(portrait);
  });

  it("the note says how to remove an image", async () => {
    const user = userEvent.setup();
    const { gallery } = await openGallery(user);
    await addTwo(user, gallery);
    expect(within(gallery).getByText("Images you add stay on this device. Pick one and press × to remove it from the gallery.")).toBeTruthy();
  });
});
