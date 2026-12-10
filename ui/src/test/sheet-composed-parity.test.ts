// @vitest-environment node
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { webkit, type Browser } from "playwright";

// #87 (spec §13, §20 "Parity"): the sheet preview is drawn from the same display list as the PDF, with the PDF's own
// fonts embedded, so every page of the HTML looks like the PDF page. The fixtures come from the Rust test
// `crates/borealis-sheet/tests/html_composed.rs` (it fails when they are stale): each preset's HTML and its PDF pages
// rasterised by poppler at 72 dpi. Here WebKit draws each HTML page at the same size (1 pt = 1 px) and the two rasters
// are compared after a 3 x 3 box blur, which forgives anti-aliasing but not a misplaced word, rule or box.
// Needs Playwright's WebKit (`npx playwright install webkit`; CI installs it before the UI tests).

const FIXTURES = resolve(__dirname, "../../../e2e/fixtures/sheet-composed");
/** A pixel differs when a channel of the blurred rasters moves by more than this. */
const CHANNEL_TOLERANCE = 48;
/** Share of differing pixels allowed per page. */
const MAX_DIFF_SHARE = 0.01;

interface Case { name: string; pages: number }

const cases: Case[] = readFileSync(resolve(FIXTURES, "index.txt"), "utf8")
  .trim()
  .split("\n")
  .map((line) => {
    const [name, pages] = line.split(" ");
    return { name: name as string, pages: Number(pages) };
  });

let browser: Browser;
beforeAll(async () => { browser = await webkit.launch(); });
afterAll(async () => { await browser?.close(); });

/** Screenshots of every page of `html` at 1 CSS pt = 1 device px (pages are sized in pt; 1 pt = 4/3 CSS px). */
async function pageShots(html: string): Promise<Buffer[]> {
  const context = await browser.newContext({ deviceScaleFactor: 0.75, viewport: { width: 900, height: 1200 } });
  try {
    const page = await context.newPage();
    await page.setContent(html.replace("</head>", "<style>body{background:#fff}.desk{padding:0}.page{margin:0;box-shadow:none}</style></head>"));
    await page.evaluate(async () => { await document.fonts.ready; });
    const sections = await page.$$("section.page");
    const shots: Buffer[] = [];
    // One page at a time at the top of the frame: an A4 page is a fractional number of pixels tall, so later pages
    // would start between pixels.
    for (let i = 0; i < sections.length; i++) {
      await page.evaluate((shown) => {
        document.querySelectorAll<HTMLElement>("section.page").forEach((s, j) => { s.style.display = j === shown ? "" : "none"; });
      }, i);
      shots.push(await (sections[i] as (typeof sections)[number]).screenshot());
    }
    return shots;
  } finally {
    await context.close();
  }
}

/** Share of differing pixels between two PNGs (cropped to the smaller size), decoded and compared in the browser. */
async function diffShare(a: Buffer, b: Buffer): Promise<number> {
  const page = await browser.newPage();
  try {
    return await page.evaluate(async ([pa, pb, tolerance]) => {
      const load = (b64: string) => new Promise<HTMLImageElement>((done, fail) => {
        const img = new Image();
        img.onload = () => done(img);
        img.onerror = () => fail(new Error("png"));
        img.src = `data:image/png;base64,${b64}`;
      });
      const [ia, ib] = await Promise.all([load(pa as string), load(pb as string)]);
      const w = Math.min(ia.width, ib.width);
      const h = Math.min(ia.height, ib.height);
      const pixels = (img: HTMLImageElement): Float32Array => {
        const canvas = document.createElement("canvas");
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext("2d") as CanvasRenderingContext2D;
        ctx.fillStyle = "#fff";
        ctx.fillRect(0, 0, w, h);
        ctx.drawImage(img, 0, 0);
        const d = ctx.getImageData(0, 0, w, h).data;
        const out = new Float32Array(w * h * 3);
        for (let y = 0; y < h; y++) {
          for (let x = 0; x < w; x++) {
            for (let c = 0; c < 3; c++) {
              let sum = 0;
              let n = 0;
              for (let dy = -1; dy <= 1; dy++) {
                for (let dx = -1; dx <= 1; dx++) {
                  const xx = x + dx;
                  const yy = y + dy;
                  if (xx >= 0 && yy >= 0 && xx < w && yy < h) {
                    sum += d[(yy * w + xx) * 4 + c] as number;
                    n++;
                  }
                }
              }
              out[(y * w + x) * 3 + c] = sum / n;
            }
          }
        }
        return out;
      };
      const da = pixels(ia);
      const db = pixels(ib);
      let bad = 0;
      for (let i = 0; i < w * h; i++) {
        for (let c = 0; c < 3; c++) {
          if (Math.abs((da[i * 3 + c] as number) - (db[i * 3 + c] as number)) > (tolerance as number)) {
            bad++;
            break;
          }
        }
      }
      return bad / (w * h);
    }, [a.toString("base64"), b.toString("base64"), CHANNEL_TOLERANCE] as const);
  } finally {
    await page.close();
  }
}

describe("#87 the composed sheet's HTML preview matches its PDF", () => {
  it.each(cases)("$name: every page within the raster threshold", async ({ name, pages }) => {
    const shots = await pageShots(readFileSync(resolve(FIXTURES, `${name}.html`), "utf8"));
    expect(shots.length).toBe(pages);
    const shares: number[] = [];
    for (let p = 1; p <= pages; p++) {
      const pdf = readFileSync(resolve(FIXTURES, `${name}-p${p}.png`));
      shares.push(await diffShare(shots[p - 1] as Buffer, pdf));
    }
    const over = shares.map((s, i) => ({ page: i + 1, share: s })).filter((s) => s.share > MAX_DIFF_SHARE);
    expect(over, `pages over ${MAX_DIFF_SHARE * 100}% differing pixels`).toEqual([]);
  }, 120_000);
});
