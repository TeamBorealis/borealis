/// <reference types="vitest" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { readFileSync } from "node:fs";
import { phoneLandscapeCss } from "./src/lib/phoneLandscapeCss";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
    // #87 hidden switch for the web mock: `BOREALIS_SHEET_LAYOUTS=1 npm run dev` (the e2e job sets it).
    "import.meta.env.VITE_SHEET_LAYOUTS": JSON.stringify(process.env.BOREALIS_SHEET_LAYOUTS === "1" || process.env.VITE_SHEET_LAYOUTS === "1" ? "1" : ""),
  },
  // U9b: phones keep the narrow layout in a landscape wider than 899 px (src/lib/phoneLandscapeCss.ts).
  css: { postcss: { plugins: [phoneLandscapeCss()] } },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    // #87: the web mock reads the built-in layouts and design manifests from crates/borealis-sheet.
    fs: { allow: [".."] },
  },
  // B-197: generous timeouts so a loaded machine does not fail tests that pass alone (src/test/setup.ts). A test's
  // own budget must exceed several findBy waits in a row; a hung test still fails, after this long.
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    testTimeout: 60_000,
    hookTimeout: 60_000,
  },
});
