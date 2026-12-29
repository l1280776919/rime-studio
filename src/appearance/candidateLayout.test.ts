import { expect, it } from "vitest";
import {
  compactLayout,
  layoutName,
  sizes,
  layoutFields,
  exportableLayout,
  previewLayout,
} from "./candidateLayout";

it("models inherited Weasel spacing and reduces both popup dimensions", () => {
  const full = previewLayout({
    margin_x: 8,
    margin_y: 8,
    spacing: 13,
    candidate_spacing: 22,
    hilite_spacing: 6,
    hilite_padding_x: 8,
    hilite_padding_y: 8,
  });
  expect(full).toMatchObject({
    candidateGap: 22,
    codeGap: 16,
    marginX: 8,
    marginY: 8,
    labelGap: 6,
  });
  expect(previewLayout(compactLayout)).toMatchObject({
    candidateGap: 10,
    codeGap: 6,
    marginX: 6,
    marginY: 4,
    labelGap: 3,
  });
  expect(previewLayout({ ...compactLayout, candidate_spacing: 1 }).candidateGap).toBe(8);
  expect(
    previewLayout({ ...compactLayout, horizontal: false, candidate_spacing: 1 }).candidateGap,
  ).toBe(4);
  expect(previewLayout({ ...compactLayout, inline_preedit: false }).labelGap).toBe(4);
  expect(previewLayout({ margin_x: -1 })).toMatchObject({ hidden: true, marginX: 4 });
});

it("keeps sizes in range without changing scheme or typing behavior", () => {
  for (const { label, layout } of sizes) {
    expect(layoutName(layout)).toBe(label);
    for (const { key, min, max } of layoutFields) {
      expect(layout[key]).toBeGreaterThanOrEqual(min);
      expect(layout[key]).toBeLessThanOrEqual(max);
    }
    const config = {
      ...layout,
      horizontal: false,
      inline_preedit: true,
      page_size: 9,
      theme_name: "user",
      font_face: "My Font",
    };
    expect(exportableLayout(config)).toEqual(layout);
  }
  expect(layoutName({ ...compactLayout, margin_x: 11 })).toBeUndefined();
});

it("leaves special inherited dimensions out of portable themes", () => {
  const layout = exportableLayout({
    ...compactLayout,
    margin_y: -1,
    corner_radius: 62,
    label_font_point: 0,
  });
  expect(layout).not.toHaveProperty("margin_y");
  expect(layout).not.toHaveProperty("corner_radius");
  expect(layout.label_font_point).toBe(0);
});
