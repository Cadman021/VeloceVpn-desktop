import { describe, expect, it } from "vitest";
import { LANGUAGES, STRINGS } from "./i18n.jsx";

// هر زبان باید دقیقاً همان کلیدهای انگلیسی را داشته باشد؛ کلیدِ گم‌شده
// در UI به متن خام کلید برمی‌گردد و کلیدِ اضافی یعنی انگلیسی جا مانده.
const enKeys = Object.keys(STRINGS.en).sort();

describe("i18n parity", () => {
  it("english has translations", () => {
    expect(enKeys.length).toBeGreaterThan(20);
  });

  for (const lang of LANGUAGES) {
    it(`${lang.code} has exactly the english key set`, () => {
      const dict = STRINGS[lang.code];
      expect(dict, `${lang.code} is missing from STRINGS`).toBeDefined();
      expect(Object.keys(dict).sort()).toEqual(enKeys);
    });

    it(`${lang.code} has no empty strings`, () => {
      for (const [key, value] of Object.entries(STRINGS[lang.code])) {
        expect(typeof value === "string" && value.trim().length > 0, `${lang.code}.${key}`).toBe(
          true,
        );
      }
    });
  }

  it("every language listed in LANGUAGES has a dictionary", () => {
    for (const lang of LANGUAGES) {
      expect(STRINGS[lang.code]).toBeDefined();
    }
  });
});
