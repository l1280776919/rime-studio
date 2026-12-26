import { describe, expect, it } from "vitest";
import type { PhraseEntry } from "../types";
import {
  countDuplicatePhrases,
  dedupePhrases,
  importPhrases,
  paginateItems,
  phraseKey,
  parsePhraseImport,
  previewPhraseImport,
  isValidPhrase,
} from "./phrases";

describe("phrase helpers", () => {
  it("builds a stable duplicate key", () => {
    expect(phraseKey({ text: " 你好 ", code: "NH", weight: 1 })).toBe(
      JSON.stringify([" 你好 ", "NH"]),
    );
  });

  it("counts duplicates by text and code", () => {
    const phrases = [
      { text: "你好", code: "nh", weight: 1 },
      { text: "你好", code: "nh", weight: 9 },
      { text: "世界", code: "sj", weight: 1 },
    ];
    expect(countDuplicatePhrases(phrases)).toBe(1);
  });

  it("keeps the higher-weight duplicate", () => {
    const phrases = [
      { text: "你好", code: "nh", weight: 1 },
      { text: "你好", code: "nh", weight: 9 },
    ];
    expect(dedupePhrases(phrases)).toEqual([{ text: "你好", code: "nh", weight: 9 }]);
  });

  it("paginates without overflowing", () => {
    const items = [1, 2, 3, 4, 5];
    expect(paginateItems(items, 2, 2)).toEqual({ page: 2, totalPages: 3, items: [3, 4] });
    expect(paginateItems(items, 9, 2).page).toBe(3);
  });
});

it("preserves case and spaces when deduplicating phrases", () => {
  const entries = ["Hello", "hello", " Hello "].map((text) => ({ text, code: "h", weight: 1 }));
  expect(dedupePhrases(entries)).toEqual(entries);
  expect(countDuplicatePhrases(entries)).toBe(0);
});

it("imports text before code without swapping ASCII phrases and preserves empty codes", () => {
  expect(parsePhraseImport("hello\tworld\t2\n  space  \t\t4\n---\n# comment")).toEqual([
    { text: "hello", code: "world", weight: 2 },
    { text: "  space  ", code: "", weight: 4 },
  ]);
});

it("rejects malformed import weights and fields", () => {
  expect(
    parsePhraseImport("phrase\tcode\t1oops\nphrase\tcode\t2147483648\nphrase\tcode\t1\textra"),
  ).toEqual([]);
  expect(isValidPhrase({ text: "text\nother", code: "a", weight: 1 })).toBe(false);
});

describe("phrase import preview", () => {
  it("tracks invalid source lines separately from metadata and preserves valid TSV fields", () => {
    const preview = previewPhraseImport(
      "\uFEFF  Hello, world  \t\t-1\r\n# comment\r\n\n---\n\tnh\t1\n你好,nh,+10\n错\tc\t1oops\n多 列 3 4\n...",
    );
    expect(preview.entries).toEqual([
      { text: "  Hello, world  ", code: "", weight: -1 },
      { text: "你好", code: "nh", weight: 10 },
    ]);
    expect(preview.ignored).toBe(4);
    expect(preview.invalid).toBe(3);
    expect(preview.issues).toEqual([
      { line: 5, reason: expect.stringContaining("短语内容") },
      { line: 7, reason: expect.stringContaining("权重") },
      { line: 8, reason: expect.stringContaining("列数") },
    ]);
  });

  it("handles BOM, empty pasted weights, and the full signed 32-bit range", () => {
    const preview = previewPhraseImport(
      "\uFEFF词一\tcy\t-2147483648\r词二 ce 2147483647\r词三\tcs\t\r",
    );
    expect(preview.entries.map(({ weight }) => weight)).toEqual([-2147483648, 2147483647, 1]);
    expect(preview.ignored).toBe(0);
    expect(preview.invalid).toBe(0);
  });

  it("bounds the error list without hiding the total or coercing invalid weights", () => {
    const preview = previewPhraseImport(
      ["0x10", "1.5", "1e2", "-2147483649", "2147483648"].map((w) => `词\tc\t${w}`).join("\n"),
    );
    expect(preview.entries).toEqual([]);
    expect(preview.invalid).toBe(5);
    expect(preview.issues).toHaveLength(3);
  });

  it("appends large batches without spreading arguments or mutating the previous list", () => {
    const existing = [{ text: "你好", code: "nh", weight: 1 }];
    const batch = Array<PhraseEntry>(150_000).fill({ text: "你好", code: "nh", weight: 9 });
    const appended = importPhrases(existing, batch, false);
    expect(appended).toHaveLength(150_001);
    expect(appended.at(-1)).toEqual(batch[0]);
    expect(existing).toHaveLength(1);
    expect(importPhrases(existing, batch, true)).toEqual([batch[0]]);
    expect(existing[0].weight).toBe(1);
  });
});
