import { expect, it } from "vitest";
import { workbenchThemes } from "./workbenchThemes";
import { presets } from "./schemes";
import { contrastRatio } from "./contrast";
import { rimeToCssColor } from "../utils/rimeColor";

it("retains all classic IDs and 17 Happy Hues palettes", () => {
  expect(new Set(presets.map(({ name }) => name)).size).toBe(29);
  expect(presets.slice(0, 12).map(({ name }) => name)).toEqual(
    [
      "blue",
      "ice",
      "night_blue",
      "dark",
      "warm",
      "bamboo",
      "midnight_cobalt",
      "slate_mist",
      "nord_frost",
      "forest_night",
      "paper_ink",
      "mac_light",
    ].map((key) => "rime_studio_" + key),
  );
});

it.each(presets)("$label has legible text at compact sizes", ({ colors }) => {
  for (const [paper, ink] of [
    [colors.back_color, colors.candidate_text_color],
    [colors.back_color, colors.label_color],
    [colors.hilited_candidate_back_color, colors.hilited_label_color],
    [colors.back_color, colors.comment_text_color],
    [colors.back_color, colors.text_color],
    [colors.hilited_back_color, colors.hilited_text_color],
    [colors.hilited_candidate_back_color, colors.hilited_candidate_text_color],
  ]) {
    expect(contrastRatio(rimeToCssColor(paper), rimeToCssColor(ink))).toBeGreaterThanOrEqual(4.5);
  }
});

it.each(workbenchThemes)("$label keeps controls legible on the selected surface", ({ tokens }) => {
  expect(contrastRatio(tokens["--action-bg"], tokens["--action-text"])).toBeGreaterThanOrEqual(4.5);
  expect(
    contrastRatio(tokens["--color-surface"], tokens["--accent-readable"]),
  ).toBeGreaterThanOrEqual(4.5);
});
