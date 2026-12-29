import { colorFields } from "./schemes";
import { layoutFields, type CandidateLayout } from "./candidateLayout";
import { cssToRimeColor, rimeToCssColor } from "../utils/rimeColor";

type ColorKey = (typeof colorFields)[number]["key"];
const legacyFields = [
  { key: "font_point", min: 10, max: 32 },
  { key: "corner_radius", min: 0, max: 24 },
  { key: "spacing", min: 0, max: 24 },
  { key: "line_spacing", min: 0, max: 24 },
] as const;

function readLayout(data: Record<string, unknown>): Partial<CandidateLayout> {
  const legacy = data.layout_version === undefined || data.layout_version === 1;
  if (!legacy && data.layout_version !== 2) throw new Error("无法识别此版本的候选窗布局。");
  const layout: Partial<CandidateLayout> = {};
  for (const { key, min, max } of legacy ? legacyFields : layoutFields) {
    if (!Object.hasOwn(data, key)) continue;
    const value = data[key];
    if (typeof value !== "number" || !Number.isInteger(value) || value < min || value > max)
      throw new Error(`${key} 应为 ${min} 至 ${max} 的整数。`);
    // Before v2 both gaps were preview-only. Weasel uses one gap in both
    // orientations and reserves "spacing" for the preedit-to-candidate gap.
    if (key === "line_spacing" || (legacy && key === "spacing")) {
      layout.candidate_spacing ??= value;
    } else layout[key] = value;
  }
  return layout;
}

function asRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function availableThemeName(preferred: string, names: string[]) {
  const taken = new Set(names);
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? "" : String(n);
    // The editor and importer share a 120-character limit. Leave room for
    // collision suffixes without splitting a UTF-16 surrogate pair.
    const base = preferred
      .slice(0, 120 - suffix.length)
      .replace(/[\uD800-\uDBFF]$/, "")
      .trimEnd();
    const name = base + suffix;
    if (!taken.has(name)) return name;
  }
}

/** Only accept the color and layout fields the editor can export. */
export function parseThemeJson(text: string) {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error("无法解析 JSON，请检查引号和逗号。");
  }
  if (!asRecord(data) || !asRecord(data.colors)) throw new Error("缺少 colors 配色对象。");
  const name = typeof data.theme_name === "string" ? data.theme_name.trim() : "";
  if (name && (name.length > 120 || /[/\\]/.test(name) || /\p{Cc}/u.test(name))) {
    throw new Error("配置标识不能超过 120 个字符或包含斜杠、控制字符。");
  }
  const label = (typeof data.label === "string" && data.label.trim()) || name;
  if (label.length > 120 || /\p{Cc}/u.test(label))
    throw new Error("主题名称不能超过 120 个字符或包含控制字符。");
  const colors: Partial<Record<ColorKey, string>> = {};
  for (const { key, label } of colorFields) {
    if (!Object.hasOwn(data.colors, key)) continue;
    const raw = data.colors[key];
    const value = typeof raw === "string" ? raw.trim() : "";
    const css = rimeToCssColor(value, "");
    if (!css)
      throw new Error(`${label}格式无效，请填写 0xBBGGRR、0xAABBGGRR、#RRGGBB 或 #RRGGBBAA。`);
    colors[key] = value.startsWith("#")
      ? cssToRimeColor(css)
      : "0x" + value.replace(/^0x/i, "").toUpperCase();
  }
  if (!Object.keys(colors).length) throw new Error("未找到可导入的颜色。");
  const layout = readLayout(data);
  return { name, label, colors, layout };
}
