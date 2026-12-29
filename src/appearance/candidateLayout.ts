import type { AppearanceConfig } from "../types";

// Values are Weasel units. Do not include the user's scheme, page size, font
// families, orientation or inline_preedit in size presets.
export const layoutFields = [
  { key: "font_point", label: "候选字号", min: 10, max: 32, unit: "pt" },
  { key: "label_font_point", label: "序号字号", min: 0, max: 28, unit: "pt" },
  { key: "comment_font_point", label: "注释字号", min: 0, max: 28, unit: "pt" },
  { key: "margin_x", label: "左右留白", min: 0, max: 40, unit: "px" },
  { key: "margin_y", label: "上下留白", min: 0, max: 40, unit: "px" },
  { key: "border_width", label: "边框宽度", min: 0, max: 24, unit: "px" },
  { key: "candidate_spacing", label: "候选间距", min: 0, max: 60, unit: "px" },
  { key: "hilite_spacing", label: "序号间距", min: 0, max: 24, unit: "px" },
  { key: "spacing", label: "编码区间距", min: 0, max: 40, unit: "px" },
  { key: "hilite_padding_x", label: "高亮左右留白", min: 0, max: 24, unit: "px" },
  { key: "hilite_padding_y", label: "高亮上下留白", min: 0, max: 24, unit: "px" },
  { key: "round_corner", label: "高亮圆角", min: 0, max: 24, unit: "px" },
  { key: "corner_radius", label: "窗口圆角", min: 0, max: 24, unit: "px" },
] as const;

export type LayoutKey = (typeof layoutFields)[number]["key"];
export type CandidateLayout = Pick<AppearanceConfig, LayoutKey>;

export const compactLayout: CandidateLayout = {
  font_point: 11,
  label_font_point: 9,
  comment_font_point: 9,
  margin_x: 6,
  margin_y: 4,
  border_width: 1,
  candidate_spacing: 10,
  hilite_spacing: 3,
  spacing: 6,
  hilite_padding_x: 4,
  hilite_padding_y: 2,
  round_corner: 4,
  corner_radius: 7,
};
export const sizes = [
  { label: "紧凑", layout: compactLayout },
  {
    label: "标准",
    layout: {
      font_point: 12,
      label_font_point: 10,
      comment_font_point: 10,
      margin_x: 8,
      margin_y: 6,
      border_width: 1,
      candidate_spacing: 14,
      hilite_spacing: 4,
      spacing: 8,
      hilite_padding_x: 5,
      hilite_padding_y: 3,
      round_corner: 5,
      corner_radius: 8,
    },
  },
  {
    label: "宽松",
    layout: {
      font_point: 14,
      label_font_point: 11,
      comment_font_point: 11,
      margin_x: 10,
      margin_y: 8,
      border_width: 1,
      candidate_spacing: 18,
      hilite_spacing: 5,
      spacing: 12,
      hilite_padding_x: 6,
      hilite_padding_y: 4,
      round_corner: 6,
      corner_radius: 10,
    },
  },
] satisfies { label: string; layout: CandidateLayout }[];

export function layoutName(config: CandidateLayout) {
  return sizes.find(({ layout }) => layoutFields.every(({ key }) => config[key] === layout[key]))
    ?.label;
}

// External profiles may contain special settings such as negative margins
// that hide the native popup. Only export values the importer can validate.
export function exportableLayout(config: CandidateLayout): Partial<CandidateLayout> {
  const layout: Partial<CandidateLayout> = {};
  for (const { key, min, max } of layoutFields) {
    const value = config[key];
    if (Number.isInteger(value) && value >= min && value <= max) layout[key] = value;
  }
  return layout;
}

// Weasel 0.18 _UpdateUIStyle clamps spacing to prevent overlapping highlights.
// Padding extends the highlight outside the glyphs; it is not added to each gap.
export function previewLayout(config: Partial<AppearanceConfig>) {
  const c = { ...compactLayout, ...config };
  const x = c.hilite_padding_x;
  const y = c.hilite_padding_y;
  return {
    marginX: Math.max(x, Math.abs(c.margin_x)),
    marginY: Math.max(y, Math.abs(c.margin_y)),
    hidden: c.margin_x < 0 || c.margin_y < 0,
    codeGap: Math.max(c.spacing, 2 * y),
    candidateGap: Math.max(c.candidate_spacing, 2 * (c.horizontal === false ? y : x)),
    labelGap: c.inline_preedit === false ? Math.max(c.hilite_spacing, x) : c.hilite_spacing,
  };
}
