import { describe, expect, it } from "vitest";
import { defaultRestriction } from "../pages/content/applySources";
import { sourceKey } from "../pages/content/sourceFilters";

/**
 * GitHub #92 (reported by Tjop Vaoxad): one element spelled its book with a typographic apostrophe, so the Sources page
 * listed the book twice. The backend now lists it once (borealis-content `source_key`); a default source list saved
 * while the page showed the other spelling still means that book.
 */
describe("book names that differ only in quotes or spacing are one book (GitHub #92)", () => {
  it("sourceKey folds apostrophes, quotes, case and whitespace like the backend's source_key", () => {
    const plain = sourceKey(`Tester's "Grand" Guide`);
    for (const spelling of ["Tester’s “Grand” Guide", "Tester‘s ”Grand“ Guide", "Tester`s \"Grand\" Guide", "  tester's   \"GRAND\"\tguide "]) {
      expect(sourceKey(spelling)).toBe(plain);
    }
    expect(sourceKey("Testers Guide")).not.toBe(plain);
  });

  it("a saved default with the other spelling keeps the book on", () => {
    expect(defaultRestriction(["Tester’s Guide", "Other"], ["Tester's Guide", "Other", "Third"])).toEqual(["Tester's Guide", "Other"]);
    expect(defaultRestriction(["Tester’s Guide", "Tester's Guide", "Other"], ["Tester's Guide", "Other"])).toBeNull();
  });
});
