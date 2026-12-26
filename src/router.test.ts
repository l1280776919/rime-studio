import { describe, expect, it } from "vitest";
import { isPageKey, navigationGroups, PAGE_KEYS } from "./navigation";

describe("isPageKey", () => {
  it("accepts known pages", () => {
    expect(isPageKey("overview")).toBe(true);
    expect(isPageKey("editor")).toBe(true);
  });

  it("rejects unknown pages", () => {
    expect(isPageKey("configs")).toBe(false);
    expect(isPageKey("constructor")).toBe(false);
    expect(isPageKey("")).toBe(false);
  });
  it("exposes every registered page exactly once in the sidebar", () => {
    expect(navigationGroups.flatMap((group) => group.keys).sort()).toEqual([...PAGE_KEYS].sort());
  });
});
