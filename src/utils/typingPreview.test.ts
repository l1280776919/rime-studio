import { expect, it } from "vitest";
import { previewCandidates } from "./typingPreview";

it("uses local dates and times for simulated Lua triggers", () => {
  const instant = new Date(2026, 1, 1, 6, 7, 8);
  expect(previewCandidates("Date", instant)[0]).toBe("2026-02-01");
  expect(previewCandidates("time", instant)[0]).toBe("06:07:08");
  expect(previewCandidates("week", instant)[0]).toBe("星期日");
});

it("evaluates bounded arithmetic without executing scripts", () => {
  expect(previewCandidates("=1+2*3")[0]).toBe("7");
  expect(previewCandidates("= 1.5 * (3 - 5) / -2")[0]).toBe("1.5");
  for (const input of ["=1/0", "=(", "=Math.abs(-1)", "=2 3", "=1.1.2", "=".padEnd(5000, "-")]) {
    expect(previewCandidates(input)).toEqual([input]);
  }
});

it("returns safe plain text for unknown entries", () => {
  expect(previewCandidates(" NiHao ")[0]).toBe("你好");
  expect(previewCandidates("constructor")).toEqual(["constructor"]);
  expect(previewCandidates("__proto__")).toEqual(["__proto__"]);
  expect(previewCandidates(" ")).toEqual([]);
});
