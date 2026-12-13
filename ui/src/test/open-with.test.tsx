import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { renderApp } from "./utils";

// B-24: files the OS opens with Borealis ("Open with", Files > Share, Android VIEW intents).
const mock = (extra: ConstructorParameters<typeof MockApi>[0] = {}) => new MockApi({ rng: () => 0.5, ...extra });
const hero = (name: string) => ({ fileName: `${name.split(" ")[0]!.toLowerCase()}.dnd5e`, contentBase64: btoa(JSON.stringify({ name })) });

describe("Open with: character files", () => {
  it("lists a character opened while the Characters page is showing (a cold start lands there)", async () => {
    const api = mock({ mobile: true });
    renderApp("/characters", { api });
    await screen.findByRole("button", { name: /Import characters/ });
    expect(screen.queryByText(/Orla Brightwater/)).toBeNull();
    api.openedFiles = [hero("Orla Brightwater")];
    act(() => { window.dispatchEvent(new CustomEvent("borealis-open-file")); });
    expect(await screen.findByText("Imported Orla Brightwater.")).toBeTruthy();
    // The toast names the character too; the list entry is the second match.
    await waitFor(() => expect(screen.getAllByText(/Orla Brightwater/).length).toBeGreaterThan(1));
  });

  it("drains files parked before the page mounted, once", async () => {
    const api = mock({ mobile: true });
    const take = vi.spyOn(api, "takeOpenedFiles");
    const importCharacter = vi.spyOn(api, "importCharacter");
    api.openedFiles = [hero("Tamsin Reed")];
    renderApp("/characters", { api });
    expect(await screen.findByText("Imported Tamsin Reed.")).toBeTruthy();
    await waitFor(() => expect(take).toHaveBeenCalled());
    act(() => { window.dispatchEvent(new CustomEvent("borealis-open-file")); });
    await waitFor(() => expect(take.mock.calls.length).toBeGreaterThan(1));
    expect(importCharacter).toHaveBeenCalledTimes(1);
  });
});

describe("Open with: a file Android did not open (H5wn8)", () => {
  it("shows why instead of doing nothing, and imports nothing", async () => {
    // Arrange
    const api = mock({ mobile: true });
    const importCharacter = vi.spyOn(api, "importCharacter");
    const why = "\u201cEmber.borealis-pack.zip\u201d is a file Borealis shared itself, so it was not opened again.";
    renderApp("/characters", { api });
    await screen.findByRole("button", { name: /Import characters/ });

    // Act
    api.openedFiles = [{ fileName: "Ember.borealis-pack.zip", contentBase64: "", refused: why }];
    act(() => { window.dispatchEvent(new CustomEvent("borealis-open-file")); });

    // Assert
    expect(await screen.findByText(why)).toBeTruthy();
    expect(importCharacter).not.toHaveBeenCalled();
  });
});

describe("Open with: a sheet layout file that starts the app (#87)", () => {
  it("is imported to My layouts, not read as a character, when it was parked before the settings arrived", async () => {
    // Arrange: a cold start. The OS parked the file before the app mounted, so it is drained on the first render.
    const api = mock({ mobile: true, sheetLayouts: true });
    const importCharacter = vi.spyOn(api, "importCharacter");
    const importLayout = vi.spyOn(api, "importLayout");
    const file = await api.exportLayout({ layoutId: "builtin:compact" });
    api.openedFiles = [{ fileName: file.fileName, contentBase64: file.dataBase64 ?? "" }];

    // Act
    renderApp("/characters", { api });

    // Assert
    expect(await screen.findByText(/^Imported "Compact \(one page\)" to My layouts\./)).toBeTruthy();
    expect(importLayout).toHaveBeenCalledTimes(1);
    expect(importCharacter).not.toHaveBeenCalled();
  });
});

describe("Open with: a .json that is not a Borealis file (#87 M7)", () => {
  // Since #87 run 2, Android and iOS offer Borealis for every .json; one that is neither a character nor a sheet layout
  // used to say "Invalid character file: not a borealis-character file".
  const json = (fileName: string, value: unknown) => ({ fileName, contentBase64: btoa(JSON.stringify(value)) });

  it("says it is not a Borealis character or sheet layout file, and imports nothing", async () => {
    // Arrange
    const api = mock({ mobile: true, sheetLayouts: true });
    const importCharacter = vi.spyOn(api, "importCharacter");
    const importLayout = vi.spyOn(api, "importLayout");
    renderApp("/characters", { api });
    await screen.findByRole("button", { name: /Import characters/ });

    // Act
    api.openedFiles = [json("tsconfig.json", { compilerOptions: { strict: true } })];
    act(() => { window.dispatchEvent(new CustomEvent("borealis-open-file")); });

    // Assert
    expect(await screen.findByText("tsconfig.json is not a Borealis character or sheet layout file.")).toBeTruthy();
    expect(importCharacter).not.toHaveBeenCalled();
    expect(importLayout).not.toHaveBeenCalled();
  });

  it("reads a layout by its content when the file lost its .sheet-layout.json name, and a character by its format", async () => {
    // Arrange
    const api = mock({ mobile: true, sheetLayouts: true });
    const importCharacter = vi.spyOn(api, "importCharacter");
    const importLayout = vi.spyOn(api, "importLayout");
    const layout = await api.exportLayout({ layoutId: "builtin:classic" });
    renderApp("/characters", { api });
    await screen.findByRole("button", { name: /Import characters/ });

    // Act
    api.openedFiles = [
      { fileName: "classic.json", contentBase64: layout.dataBase64 ?? "" },
      json("hero.json", { format: "borealis-character", name: "Wren Ashdown" }),
    ];
    act(() => { window.dispatchEvent(new CustomEvent("borealis-open-file")); });

    // Assert
    expect(await screen.findByText(/^Imported "Classic" to My layouts\./)).toBeTruthy();
    expect(await screen.findByText("Imported Wren Ashdown.")).toBeTruthy();
    expect(importLayout).toHaveBeenCalledTimes(1);
    expect(importCharacter).toHaveBeenCalledTimes(1);
  });
});
