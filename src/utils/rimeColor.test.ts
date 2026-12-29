import { describe, expect, it } from "vitest";
import { cssFontFamily, cssToRimeColor, formatCandidateLabel, rimeToCssColor } from "./rimeColor";

describe("rimeToCssColor", () => {
  it("swaps Weasel BGR to CSS RGB", () => {
    expect(rimeToCssColor("0x0000FF")).toBe("#FF0000");
    expect(rimeToCssColor("0xFFF6F0")).toBe("#F0F6FF");
    expect(rimeToCssColor("0xD48E3B")).toBe("#3B8ED4");
  });

  it("keeps CSS hex as-is", () => {
    expect(rimeToCssColor("#3B8ED4")).toBe("#3B8ED4");
  });

  it("applies alpha from 0xAABBGGRR", () => {
    expect(rimeToCssColor("0x800000FF")).toBe("rgba(255, 0, 0, 0.502)");
  });
});

describe("cssToRimeColor", () => {
  it("swaps CSS RGB back to Weasel BGR", () => {
    expect(cssToRimeColor("#FF0000")).toBe("0x0000FF");
    expect(cssToRimeColor("#F0F6FF")).toBe("0xFFF6F0");
  });
  it("converts the color picker's CSS hex alpha to Weasel ABGR", () => {
    expect(cssToRimeColor("#abcdeF80")).toBe("0x80EFCDAB");
    expect(cssToRimeColor("#01020300")).toBe("0x00030201");
    expect(cssToRimeColor("#112233ff")).toBe("0x332211");
    expect(rimeToCssColor("#12345678")).toBe("#12345678");
  });
});

describe("cssFontFamily", () => {
  it("uses the base face without Weasel ranges or weight suffixes", () => {
    expect(
      cssFontFamily("Segoe UI Emoji:23:23, Microsoft YaHei:bold, Microsoft YaHei, Segoe UI Emoji"),
    ).toBe('"Microsoft YaHei", "Segoe UI Emoji"');
    expect(cssFontFamily("Emoji:1f000:1ffff")).toBe("var(--font-sans)");
  });
  it("quotes multi-word font names", () => {
    expect(cssFontFamily("Microsoft YaHei, Segoe UI")).toBe('"Microsoft YaHei", "Segoe UI"');
  });
});

describe("formatCandidateLabel", () => {
  it("uses Weasel candidate_format tokens", () => {
    expect(formatCandidateLabel("%c. %@", 0, "你好").text).toBe("1. 你好");
    expect(formatCandidateLabel("%c%@", 9, "肿").text).toBe("0肿");
  });
  it("keeps custom formats, word contents and label fonts independent", () => {
    const value = formatCandidateLabel("[%c] %@ (%s)", 1, "100%s$&", "示例");
    expect(value.text).toBe("[2] 100%s$& (示例)");
    expect(value.parts.filter((part) => !part.label)).toEqual([{ text: "100%s$&", label: false }]);
    expect(formatCandidateLabel("%@", 0, "中文").text).toBe("中文");
  });
});
