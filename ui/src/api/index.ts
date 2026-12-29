import { isTauri } from "../lib/tauri";
import type { Api } from "./contract";
import { MockApi } from "./mock";
import { createTauriApi } from "./tauri";

export * from "./contract";
export { MockApi } from "./mock";
export { createTauriApi } from "./tauri";

/** Real backend inside Tauri, in-memory mock otherwise (or when VITE_USE_MOCK=1). */
export function createApi(): Api {
  const forceMock = import.meta.env.VITE_USE_MOCK === "1";
  if (isTauri() && !forceMock) return createTauriApi();
  // `?mock=mobile` simulates a phone build (no AI at all); used by the web e2e suites.
  const mobile = new URLSearchParams(window.location.search).get("mock") === "mobile";
  // `?mock=mas` simulates the Mac App Store build: a desktop store build without the AI CLI integration (MAS1).
  const macAppStore = new URLSearchParams(window.location.search).get("mock") === "mas";
  // `?mockPeer=<ms>` makes a simulated other device answer Send/Receive windows (web e2e of the device transfer).
  const peer = Number(new URLSearchParams(window.location.search).get("mockPeer"));
  // `?mockBundle=<file name>` is the file File > Open bundle... "picks" (`tampered.borealis` and `notabundle.borealis` are refused).
  const bundle = new URLSearchParams(window.location.search).get("mockBundle");
  // `?mockSemanticStep=<ms>` slows the simulated semantic model download (progress, pause and resume in web e2e).
  const step = Number(new URLSearchParams(window.location.search).get("mockSemanticStep"));
  // `?mockSemanticQueryMs=<ms>`: the simulated device embeds a query this slowly (above 40 ms it stays keyword-only).
  const queryMs = Number(new URLSearchParams(window.location.search).get("mockSemanticQueryMs"));
  const semantic = {
    ...(Number.isFinite(step) && step > 0 ? { stepMs: step } : {}),
    ...(Number.isFinite(queryMs) && queryMs > 0 ? { queryMs } : {}),
  };
  // `?mockClassless=dnd2024`: that edition has no classes (GitHub #10, U14 web e2e).
  const classless = new URLSearchParams(window.location.search).get("mockClassless");
  // `?mockOtherClasses=5`: that many classes only the other edition has (U14, a Class list that leaves classes out).
  const otherEditionClasses = Math.max(0, Number(new URLSearchParams(window.location.search).get("mockOtherClasses")) || 0);
  const classlessEdition = classless === "dnd2014" || classless === "dnd2024" ? classless : null;
  // `?mockNotices=1`: the seeded characters carry content notices (GitHub #11 C1 screenshots).
  const contentNotices = new URLSearchParams(window.location.search).get("mockNotices") === "1";
  // `?mockCompanions=1`: Brannoc has a granted companion and two added ones (GitHub #13 screenshots).
  const sampleCompanions = new URLSearchParams(window.location.search).get("mockCompanions") === "1";
  // `?mockAbilityOptions=1`: 2024 backgrounds offer their ability increases as one list of options, as the engine does (B5 web e2e).
  const backgroundAbilityList = new URLSearchParams(window.location.search).get("mockAbilityOptions") === "1";
  // `?creator=0`: the homebrew creator is switched off (HC3; on by default from 1.5.0, HC9).
  const creatorEnabled = new URLSearchParams(window.location.search).get("creator") !== "0";
  return new MockApi({ creatorEnabled, aiChunkDelayMs: 30, mobile, macAppStore, linkPeerAfterMs: Number.isFinite(peer) && peer > 0 ? peer : null, bundleFile: bundle, semantic, classlessEdition, otherEditionClasses, contentNotices, sampleCompanions, backgroundAbilityList });
}
