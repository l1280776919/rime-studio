import {
  Brush,
  Collection,
  Cpu,
  Document,
  EditPen,
  Files,
  FolderOpened,
  InfoFilled,
  MagicStick,
  Monitor,
} from "@element-plus/icons-vue";

// 侧栏、标题和快捷命令共用中文名称与图标，避免新增页面时漏掉搜索入口。
export const pages = {
  overview: {
    label: "概览与状态",
    icon: Monitor,
    description: "当前方案、候选预览、同步与环境诊断",
  },
  quick: {
    label: "快速设置",
    icon: MagicStick,
    description: "候选词数、横竖排、按键行为与雾凇组件",
  },
  appearance: { label: "主题配置", icon: Brush, description: "外观、候选窗配色、字体与布局" },
  schemas: { label: "方案管理", icon: Files, description: "本地方案、社区方案与双拼键位图" },
  dictionaries: {
    label: "词库管理",
    icon: Collection,
    description: "管理本地词库、导入在线词库与语法模型",
  },
  phrases: {
    label: "自定义短语",
    icon: EditPen,
    description: "编辑短语、编码和权重，批量导入导出",
  },
  ai: { label: "本地模型", icon: Cpu, description: "AI 纠错、润色、提取短语与诊断建议" },
  editor: {
    label: "配置中心",
    icon: Document,
    description: "编辑器 · 查看和编辑 YAML、TXT 和 Lua 文件",
  },
  backups: { label: "快照与备份", icon: FolderOpened, description: "差异对比、恢复与配置迁移" },
  about: { label: "关于应用", icon: InfoFilled, description: "版本更新、开源项目与运行日志" },
};

export type PageKey = keyof typeof pages;
export const PAGE_KEYS = Object.keys(pages) as PageKey[];

export const navigationGroups: { label: string; keys: PageKey[] }[] = [
  { label: "常用", keys: ["overview", "quick", "appearance"] },
  { label: "方案与词库", keys: ["schemas", "dictionaries", "phrases"] },
  { label: "工具与维护", keys: ["ai", "editor", "backups", "about"] },
];

export function isPageKey(value: string): value is PageKey {
  return Object.hasOwn(pages, value);
}
