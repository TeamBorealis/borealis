// The block catalogue for the web mock (spec §6): generated from the Rust catalogue
// (crates/borealis-sheet/src/sheet_layout/catalogue.rs through the app's `layoutCatalogue`), never copied by hand.
// `npm run gen:sheet-catalogue` rewrites `../generated/sheet-catalogue.json`; the Rust test
// `src-tauri/tests/contract_sheet_layout.rs` fails when the file and the catalogue differ.
import generated from "../generated/sheet-catalogue.json";
import type { BlockKindInfo, LayoutCatalogue } from "../types/sheetLayout";

export const MOCK_LAYOUT_CATALOGUE: LayoutCatalogue = generated as unknown as LayoutCatalogue;

export const MOCK_BLOCK_KINDS: readonly BlockKindInfo[] = MOCK_LAYOUT_CATALOGUE.kinds;

export const kindInfo = (id: string): BlockKindInfo | undefined => MOCK_BLOCK_KINDS.find((x) => x.id === id);
