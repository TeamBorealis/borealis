import { readBuffer } from "./files";

/** What a file handed to Import ("+" button, window-wide drop, Open with) is, decided by name and, for .json, by content.
 *  `fivetools`: 5etools-format homebrew or data, which the 5etools-format import reads (B-238). `layout`: a sheet layout
 *  (#87). `json`: a .json that is none of these, which Borealis does not open (#87 M7). */
export type ImportKind = "pack" | "character" | "fivetools" | "layout" | "json" | "other";

/** Extensions the rules-based importers read. Everything else needs the optional AI assistant (desktop only). */
export const RULES_IMPORT_ACCEPT = ".xml,.index,.zip,.dnd5e,.json,application/json,text/xml,application/zip";

/** The `format` marker of a native character file and of a sheet layout file. */
const CHARACTER_FORMAT = "borealis-character";
const LAYOUT_FORMAT = "borealis.sheet-layout";

const ext = (name: string) => name.toLowerCase().split(".").pop() ?? "";

/** A native character file has no content-format marker; a content pack does (or lists elements). */
function looksLikePack(text: string): boolean {
  try {
    const v: unknown = JSON.parse(text);
    if (!v || typeof v !== "object") return false;
    const o = v as Record<string, unknown>;
    return (typeof o.format === "string" && /content/i.test(o.format)) || Array.isArray(o.elements);
  } catch {
    return false;
  }
}

/** The `format` of a .json object, or null when it is not an object or does not parse. */
function jsonFormat(text: string): string | null | undefined {
  try {
    const v: unknown = JSON.parse(text);
    if (!v || typeof v !== "object" || Array.isArray(v)) return null;
    const f = (v as Record<string, unknown>).format;
    return typeof f === "string" ? f : null;
  } catch {
    return undefined;
  }
}

/** Entity arrays only 5etools-format data has (the importer reads more; these are enough to recognise a file). */
const FIVETOOLS_ARRAYS = ["spell", "item", "baseitem", "magicvariant", "monster", "class", "subclass", "classFeature", "subclassFeature",
  "race", "subrace", "feat", "background", "optionalfeature", "language", "condition"];

/** A 5etools-format homebrew or data file: a `_meta` block or 5etools-format entity arrays, and no Borealis `elements`. */
export function looksLikeFiveTools(text: string): boolean {
  try {
    const v: unknown = JSON.parse(text);
    if (!v || typeof v !== "object" || Array.isArray(v)) return false;
    const o = v as Record<string, unknown>;
    if ("elements" in o) return false;
    const meta = o._meta;
    return (!!meta && typeof meta === "object" && !Array.isArray(meta)) || FIVETOOLS_ARRAYS.some((k) => Array.isArray(o[k]));
  } catch {
    return false;
  }
}

/** True for a `.json` file whose content is 5etools-format data (TextDecoder drops a byte order mark). */
export async function isFiveToolsFile(file: File): Promise<boolean> {
  return ext(file.name) === "json" && looksLikeFiveTools(new TextDecoder().decode(await readBuffer(file)));
}

/** XML, .index and .zip go to the pack importer, .dnd5e to the character importer, .json by sniffing (a 5etools-format
 *  file to the 5etools-format import); the rest is "other". */
export async function classifyImport(file: File): Promise<ImportKind> {
  switch (ext(file.name)) {
    case "xml":
    case "index":
    case "zip":
      return "pack";
    case "dnd5e":
      return "character";
    case "json": {
      const text = new TextDecoder().decode(await readBuffer(file));
      if (looksLikePack(text)) return "pack";
      if (looksLikeFiveTools(text)) return "fivetools";
      const format = jsonFormat(text);
      if (format === LAYOUT_FORMAT) return "layout";
      // A character file says so; text that does not parse (a damaged character, or .dnd5e XML renamed) goes to the
      // character importer, which says what is wrong with it.
      return format === CHARACTER_FORMAT || format === undefined ? "character" : "json";
    }
    default:
      return "other";
  }
}

/** A .json that is not a Borealis file (#87 M7: every .json can be opened with Borealis on phones). */
export function notBorealisJsonMessage(name: string, layouts: boolean): string {
  return `${name} is not a Borealis character${layouts ? " or sheet layout" : ""} file.`;
}

/** The neutral message for a file the rules-based importers cannot read. Only a build with the AI CLI integration
 * (`aiAvailable`) mentions the AI assistant. */
export function unsupportedImportMessage(names: readonly string[], aiAvailable: boolean): string {
  const list = names.join(", ");
  return !aiAvailable
    ? `${list} cannot be imported here. Use an .xml, .index, .zip, .dnd5e or .json file.`
    : `${list} cannot be imported directly. PDFs, photos and plain text need the optional AI assistant (turn it on in Application Settings > AI Assistant). You can also use an .xml, .index, .zip, .dnd5e or .json file.`;
}
