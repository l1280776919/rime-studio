import { expect, it } from "vitest";
import { parseThemeJson, availableThemeName } from "./themeTransfer";

it("accepts exported zero layout values and preserves alpha colors", () => {
  const data = {
    theme_name: "小狼毫",
    colors: { back_color: "0x80BBCCDD", text_color: "#123", border_color: "#12345680" },
    font_point: 13,
    corner_radius: 0,
    spacing: 0,
    line_spacing: 0,
  };
  expect(parseThemeJson(JSON.stringify(data))).toEqual({
    name: "小狼毫",
    label: "小狼毫",
    colors: { back_color: "0x80BBCCDD", text_color: "0x332211", border_color: "0x80563412" },
    layout: { font_point: 13, corner_radius: 0, spacing: 0, line_spacing: 0 },
  });
});

it("keeps the display label separate from a round-tripped configuration key", () => {
  const data = {
    theme_name: "rime_studio_blue_copy",
    label: " 雾 / 蓝 ",
    colors: { back_color: "#fff" },
  };
  const result = parseThemeJson(JSON.stringify(data));
  expect(result.name).toBe(data.theme_name);
  expect(result.label).toBe("雾 / 蓝");
  expect(() => parseThemeJson(JSON.stringify({ ...data, label: "a\nb" }))).toThrow();
});

it("imports only recognized theme properties and avoids overwriting an existing copy", () => {
  expect(
    parseThemeJson(
      '{"colors":{"text_color":"0x123456","theme_name":"other","font_point":18,"__proto__":{}}}',
    ).colors,
  ).toEqual({ text_color: "0x123456" });
  expect(availableThemeName("blue_copy", ["blue_copy", "blue_copy2"])).toBe("blue_copy3");
});

it("can reimport a duplicate with a long name even at a surrogate boundary", () => {
  const prefix = "rime_studio_".padEnd(119, "z");
  const name = availableThemeName(prefix + "🦥", [prefix]);
  expect(name).toBe(prefix + "2");
  expect(
    parseThemeJson(JSON.stringify({ theme_name: name, colors: { text_color: "#fff" } })).name,
  ).toBe(name);
});

it.each([
  "{",
  "null",
  '{"colors":[]}',
  '{"colors":{}}',
  '{"colors":{"text_color":1}}',
  '{"colors":{"text_color":"#fff"},"font_point":-2}',
  '{"colors":{"text_color":"#abc"},"theme_name":"a/b"}',
])("rejects malformed themes before applying changes (%s)", (input) => {
  expect(() => parseThemeJson(input)).toThrow();
});
