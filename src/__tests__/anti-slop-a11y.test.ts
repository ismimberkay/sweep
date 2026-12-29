import { describe, expect, it } from "vitest";
import en from "../i18n/en.json";
import tr from "../i18n/tr.json";

const srcCodeModules = import.meta.glob<string>(
  ["../**/*.tsx", "../**/*.ts", "!../__tests__/**"],
  { query: "?raw", import: "default", eager: true },
);

const rustModules = import.meta.glob<string>(
  ["../../src-tauri/src/commands.rs", "../../src-tauri/src/lib.rs"],
  { query: "?raw", import: "default", eager: true },
);

async function readIndexCss(): Promise<string> {
  const fsSpec = ["node", "fs"].join(":");
  const pathSpec = ["node", "path"].join(":");
  const fsMod = (await import(/* @vite-ignore */ fsSpec)) as {
    readFileSync: (p: string, encoding: string) => string;
  };
  const pathMod = (await import(/* @vite-ignore */ pathSpec)) as {
    join: (...parts: string[]) => string;
  };
  const proc = (globalThis as unknown as { process: { cwd: () => string } }).process;
  return fsMod.readFileSync(pathMod.join(proc.cwd(), "src", "styles", "index.css"), "utf8");
}

function collectLeafStrings(node: Record<string, unknown>, prefix = ""): [string, string][] {
  const out: [string, string][] = [];
  for (const [k, v] of Object.entries(node)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (typeof v === "string") {
      out.push([full, v]);
    } else if (v && typeof v === "object") {
      out.push(...collectLeafStrings(v as Record<string, unknown>, full));
    }
  }
  return out;
}

describe("Anti-slop & accessibility static checklist", () => {
  it("forbids React.FC, transition-all, min-h-screen, bg-clip-text, and bare ease-in", async () => {
    const css = await readIndexCss();
    const allFiles: Record<string, string> = { ...srcCodeModules, "../styles/index.css": css };
    expect(Object.keys(allFiles).length).toBeGreaterThan(10);

    for (const [file, content] of Object.entries(allFiles)) {
      expect(content, `${file} uses React.FC`).not.toMatch(/\bReact\.FC\b/);
      expect(content, `${file} uses transition-all`).not.toMatch(/\btransition-all\b|transition:\s*all/);
      expect(content, `${file} uses min-h-screen`).not.toMatch(/\bmin-h-screen\b/);
      expect(content, `${file} uses bg-clip-text`).not.toMatch(/\bbg-clip-text\b/);
      expect(content, `${file} uses bare ease-in`).not.toMatch(/\bease-in\b(?!-out)/);
    }
  });

  it("uses OKLCH tokens without raw hex colors in styles or non-brand-mark TSX", async () => {
    const css = await readIndexCss();
    for (const [file, content] of Object.entries({ ...srcCodeModules, "../styles/index.css": css })) {
      if (file.endsWith("BrandLogo.tsx")) {
        continue;
      }
      expect(content, `${file} contains raw hex color`).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    }
  });

  it("avoids numeric && in JSX and three-dot ellipsis in i18n UI copy", () => {
    for (const [file, content] of Object.entries(srcCodeModules)) {
      if (!file.endsWith(".tsx")) {
        continue;
      }
      expect(content, `${file} uses .length && in JSX`).not.toMatch(/\.length\s*&&/);
      expect(content, `${file} uses count && in JSX`).not.toMatch(/\{\s*\w*count\w*\s*&&/i);
    }

    for (const [localeName, dict] of [
      ["en.json", en],
      ["tr.json", tr],
    ] as const) {
      for (const [key, value] of collectLeafStrings(dict)) {
        expect(value.trim().length, `${localeName}:${key} is empty`).toBeGreaterThan(0);
        expect(value, `${localeName}:${key} uses '...' instead of '…'`).not.toContain("...");
      }
    }
  });

  it("enforces prefers-reduced-motion in global stylesheet", async () => {
    const css = await readIndexCss();
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
  });

  it("verifies every Tauri invoke command in tauri.ts is registered in src-tauri", () => {
    const tauriTs = srcCodeModules["../lib/tauri.ts"];
    const commandsRs = rustModules["../../src-tauri/src/commands.rs"];
    const libRs = rustModules["../../src-tauri/src/lib.rs"];

    expect(tauriTs).toBeDefined();
    expect(commandsRs).toBeDefined();
    expect(libRs).toBeDefined();

    const invoked = Array.from(
      tauriTs.matchAll(/invoke(?:<[^>]+>)?\(\s*"([a-z0-9_]+)"/g),
      (m) => m[1],
    );
    expect(invoked.length).toBeGreaterThanOrEqual(9);
    expect(invoked).toContain("search_item_on_web");

    for (const cmd of invoked) {
      expect(commandsRs, `missing #[tauri::command] fn ${cmd}`).toMatch(
        new RegExp(`pub\\s+(?:async\\s+)?fn\\s+${cmd}\\b`),
      );
      expect(libRs, `${cmd} not registered in generate_handler!`).toMatch(
        new RegExp(`\\b${cmd}\\b`),
      );
    }

    const listened = Array.from(
      tauriTs.matchAll(/listen(?:<[^>]+>)?\(\s*"([^"]+)"/g),
      (m) => m[1],
    );
    for (const evt of listened) {
      expect(commandsRs, `event ${evt} not emitted in commands.rs`).toContain(`"${evt}"`);
    }
  });
});
