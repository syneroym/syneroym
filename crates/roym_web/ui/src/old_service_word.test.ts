//! No Hub wire string, Fluent id or Fluent value still names the old
//! `directory` service. Hub class names and file names are not wire names.

import { describe, expect, it } from "vitest";

const files = import.meta.glob<string>("./**/*.ts", {
  query: "?raw",
  import: "default",
  eager: true,
});
const catalogs = import.meta.glob<string>("./i18n/**/*.ftl", {
  query: "?raw",
  import: "default",
  eager: true,
});

const SELF = "old_service_word.test.ts";
const OLD = /directory/i;

const TS_PATTERNS: Array<[string, RegExp]> = [
  ["a method or wire string", /["'`]directory\./i],
  ["a bare directory string value", /["'`]directory["'`]/i],
];

describe("the Hub's wire and string names", () => {
  it("do not name the old service", () => {
    const found: string[] = [];
    for (const [path, text] of Object.entries(files)) {
      if (path.endsWith(SELF)) continue;
      for (const [what, pattern] of TS_PATTERNS) {
        if (pattern.test(text)) found.push(`${path}: ${what}`);
      }
    }
    expect(found).toEqual([]);
  });

  it("have no Fluent id or value that names the old service", () => {
    const found: string[] = [];
    for (const [path, text] of Object.entries(catalogs)) {
      for (const line of text.split("\n")) {
        if (line.startsWith("#") || line.trim() === "") continue;
        const equals = line.indexOf("=");
        const id = equals === -1 ? line : line.slice(0, equals);
        const value = equals === -1 ? "" : line.slice(equals + 1);
        if (OLD.test(id)) found.push(`${path}: id ${id.trim()}`);
        if (OLD.test(value)) found.push(`${path}: value ${id.trim()}`);
      }
    }
    expect(found).toEqual([]);
  });
});
