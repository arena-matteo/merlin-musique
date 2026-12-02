import { describe, expect, it } from "vitest";
import { dictionaries, keysOf, translate } from "./index";

describe("i18n", () => {
  it("Italian and English have exactly the same keys", () => {
    expect(keysOf(dictionaries.en).sort()).toEqual(
      keysOf(dictionaries.it).sort(),
    );
  });

  it("no empty strings", () => {
    for (const lang of ["it", "en"] as const) {
      for (const k of keysOf(dictionaries[lang])) {
        expect(
          translate(lang, k as never).trim().length,
          `${lang}:${k}`,
        ).toBeGreaterThan(0);
      }
    }
  });

  it("placeholders match between languages", () => {
    const ph = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join(",");
    for (const k of keysOf(dictionaries.it)) {
      expect(ph(translate("en", k as never)), k).toBe(
        ph(translate("it", k as never)),
      );
    }
  });

  it("interpolates parameters", () => {
    expect(translate("it", "settings.exported", { n: 3 })).toBe(
      "Log esportati: 3 file.",
    );
    expect(translate("en", "settings.version", { version: "0.1.0" })).toBe(
      "Version 0.1.0",
    );
  });

  it("copy avoids exclamation storms (STYLE_GUIDE §2)", () => {
    for (const lang of ["it", "en"] as const) {
      for (const k of keysOf(dictionaries[lang]))
        expect(translate(lang, k as never)).not.toMatch(/!!/);
    }
  });
});
