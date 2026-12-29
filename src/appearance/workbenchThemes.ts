import { happyHuesPalettes } from "./happyHues";

import { blend, contrastRatio, luminance, readableAccent, readableText } from "./contrast";

const mix = (color: string, percent: number, base: string) =>
  `color-mix(in srgb, ${color} ${percent}%, ${base})`;

/** 将官网语义色映射到现有工作台及 Element Plus 变量，保留页面布局。 */
export const workbenchThemes = happyHuesPalettes.map((palette) => {
  const { id, background, headline, paragraph, button, buttonText, secondary, tertiary } = palette;
  const dark = luminance(background) < 0.18;
  const standard = id === 3;
  const ink = standard ? "#152d47" : headline;
  const detail = readableText(background, paragraph, ink);
  const link = standard ? "#155ea6" : readableAccent(background, button, ink);
  const action = standard
    ? "#1667bc"
    : contrastRatio(button, background) >= 2.8
      ? button
      : blend(button, ink, 0.25);
  const soft = mix(ink, 4, background);
  const line = mix(ink, dark ? 20 : 14, background);
  const tokens: Record<string, string> = {
    "--workspace-bg": standard ? "#f4f7fb" : mix(ink, dark ? 4 : 3, background),
    "--accent-readable": link,
    "--action-bg": action,
    "--action-text": readableText(action, buttonText, ink, background),
    "--color-bg": background,
    "--color-surface": background,
    "--color-surface-soft": soft,
    "--color-surface-hover": mix(button, 12, background),
    "--color-line": line,
    "--color-line-soft": mix(ink, dark ? 12 : 8, background),
    "--color-muted": detail,
    "--color-accent": button,
    "--color-accent-ink": headline,
    "--color-accent-soft": mix(button, 12, background),
    "--color-craft": tertiary,
    "--color-craft-soft": mix(tertiary, 12, background),
    "--color-glass": background,
    "--color-glass-card": background,
    "--color-glass-border": line,
    "--color-glass-subtle": soft,
    "--color-sidebar-bg": standard ? "#fbfdff" : mix(secondary, 5, background),
    "--workbench-button-text": readableText(button, buttonText),
    "--el-color-primary": button,
    "--el-color-primary-dark-2": mix(headline, 15, button),
    "--el-bg-color": background,
    "--el-bg-color-page": background,
    "--el-bg-color-overlay": background,
    "--el-text-color-primary": ink,
    "--el-text-color-regular": mix(ink, 38, detail),
    "--el-text-color-secondary": detail,
    "--el-text-color-placeholder": mix(paragraph, 80, background),
    "--el-text-color-disabled": mix(paragraph, 55, background),
    "--el-border-color": line,
    "--el-border-color-light": mix(headline, 10, background),
    "--el-border-color-lighter": mix(headline, 7, background),
    "--el-border-color-extra-light": soft,
    "--el-fill-color": soft,
    "--el-fill-color-blank": background,
    "--el-fill-color-light": soft,
    "--el-fill-color-lighter": soft,
    "--el-fill-color-extra-light": soft,
    "--el-fill-color-dark": mix(headline, 12, background),
    "--el-fill-color-darker": mix(headline, 18, background),
    "--el-disabled-bg-color": soft,
    "--el-disabled-text-color": mix(paragraph, 55, background),
    "--el-mask-color": mix(background, 85, "transparent"),
  };
  // 低阶色用于表面与边框，高阶色用于文本，使浅色/深色方案保持相同语义。
  for (const [step, percent] of [
    [50, 4],
    [100, 8],
    [200, 18],
    [300, 30],
    [400, 75],
  ] as const) {
    tokens[`--ink-${step}`] = mix(ink, step === 400 ? 55 : percent, background);
  }
  tokens["--ink-500"] = detail;
  tokens["--ink-600"] = mix(ink, 27, detail);
  tokens["--ink-700"] = mix(ink, 50, detail);
  tokens["--ink-800"] = mix(ink, 80, detail);
  tokens["--ink-900"] = ink;
  for (const [prefix, accent] of [
    ["brand", button],
    ["craft", tertiary],
  ]) {
    for (const [step, percent] of [
      [50, 8],
      [100, 15],
      [200, 25],
      [300, 55],
    ] as const) {
      tokens[`--${prefix}-${step}`] = mix(accent, percent, background);
    }
    for (const step of [400, 500, 600]) tokens[`--${prefix}-${step}`] = accent;
    for (const step of [700, 800, 900]) tokens[`--${prefix}-${step}`] = headline;
  }
  for (const step of [3, 5, 7, 8, 9]) {
    tokens[`--el-color-primary-light-${step}`] = mix(button, 100 - step * 10, background);
  }
  return {
    name: `happy-hues-${id}`,
    label: `Happy Hues ${String(id).padStart(2, "0")}`,
    dark,
    swatches: [background, headline, button, secondary, tertiary],
    tokens,
  };
});
