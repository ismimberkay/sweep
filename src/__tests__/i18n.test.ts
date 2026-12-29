import { describe, expect, it } from "vitest";
import en from "../i18n/en.json";
import tr from "../i18n/tr.json";

type NestedRecord = { [key: string]: string | NestedRecord };

function collectLeafKeysAndPlaceholders(
  node: NestedRecord,
  prefix = "",
): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const [key, value] of Object.entries(node)) {
    const fullKey = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "string") {
      const matches = Array.from(value.matchAll(/\{\{([a-zA-Z0-9_]+)\}\}/g))
        .map((m) => m[1])
        .sort();
      out.set(fullKey, matches);
    } else {
      for (const [k, v] of collectLeafKeysAndPlaceholders(value, fullKey)) {
        out.set(k, v);
      }
    }
  }
  return out;
}

describe("i18n en.json / tr.json parity", () => {
  it("has 100% recursive key and placeholder parity", () => {
    const enLeaves = collectLeafKeysAndPlaceholders(en as NestedRecord);
    const trLeaves = collectLeafKeysAndPlaceholders(tr as NestedRecord);

    const enKeys = Array.from(enLeaves.keys()).sort();
    const trKeys = Array.from(trLeaves.keys()).sort();

    expect(trKeys).toEqual(enKeys);

    for (const key of enKeys) {
      expect(trLeaves.get(key)).toEqual(enLeaves.get(key));
    }
  });
});
