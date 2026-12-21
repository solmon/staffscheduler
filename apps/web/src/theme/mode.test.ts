import { describe, expect, it } from "vitest";
import { parseMode, resolveMode } from "./mode";

/** Verifies FR-UI-001: light/dark/system resolution and safe parsing of stored preferences. */
describe("theme mode", () => {
  it("resolves system mode from the OS preference", () => {
    expect(resolveMode("system", true)).toBe("dark");
    expect(resolveMode("system", false)).toBe("light");
    expect(resolveMode("light", true)).toBe("light");
    expect(resolveMode("dark", false)).toBe("dark");
  });

  it("falls back to system for unknown stored values", () => {
    expect(parseMode(null)).toBe("system");
    expect(parseMode("neon")).toBe("system");
    expect(parseMode("dark")).toBe("dark");
  });
});
