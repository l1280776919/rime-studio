import { cssToRimeColor } from "../utils/rimeColor";
import { happyHuesPresets } from "./happyHues";

export const colorFields = [
  { key: "back_color", label: "背景色" },
  { key: "border_color", label: "边框色" },
  { key: "text_color", label: "编码文字" },
  { key: "candidate_text_color", label: "候选文字" },
  { key: "label_color", label: "序号文字" },
  { key: "hilited_label_color", label: "选中序号" },
  { key: "comment_text_color", label: "注释文字" },
  { key: "hilited_back_color", label: "编码高亮背景" },
  { key: "hilited_text_color", label: "编码高亮文字" },
  { key: "hilited_candidate_back_color", label: "候选高亮背景" },
  { key: "hilited_candidate_text_color", label: "候选高亮文字" },
] as const;

// Store the six native themes as RGB here and convert once at the Weasel boundary.
// Key, label, paper, stroke, text, secondary text, selection, selection text.
const classic = [
  ["blue", "浅蓝", "#F2F8FF", "#C5D8F1", "#173755", "#526B85", "#1B65C4", "#FFFFFF"],
  ["ice", "冰白", "#FFFFFF", "#D6DEE9", "#1C2A40", "#5F6F83", "#E0EDFF", "#104F9B"],
  ["night_blue", "夜蓝", "#182538", "#364A65", "#ECF4FF", "#ABC0DC", "#80B9FF", "#0C2546"],
  ["dark", "墨黑", "#202126", "#43454D", "#F1F2F6", "#B3B6C4", "#C0B5FF", "#292047"],
  ["warm", "暖橙", "#FFF8EE", "#E9D2B8", "#563421", "#865937", "#B44916", "#FFFFFF"],
  ["bamboo", "竹绿", "#F3F9F4", "#C7DFD2", "#143D32", "#4D705F", "#14765B", "#FFFFFF"],
] as const;

export const presets = [
  ...classic.map(([key, label, paper, stroke, ink, detail, selection, selectedInk]) => ({
    name: "rime_studio_" + key,
    label,
    colors: {
      back_color: cssToRimeColor(paper),
      border_color: cssToRimeColor(stroke),
      text_color: cssToRimeColor(ink),
      candidate_text_color: cssToRimeColor(ink),
      label_color: cssToRimeColor(detail),
      hilited_label_color: cssToRimeColor(selectedInk),
      comment_text_color: cssToRimeColor(detail),
      hilited_text_color: cssToRimeColor(selectedInk),
      hilited_back_color: cssToRimeColor(selection),
      hilited_candidate_text_color: cssToRimeColor(selectedInk),
      hilited_candidate_back_color: cssToRimeColor(selection),
    },
  })),
  ...happyHuesPresets,
];
