/** sRGB 相对亮度，用于背景明暗判断和按钮文字对比度计算。 */
export function luminance(hex: string): number {
  const channels = [1, 3, 5].map((start) => {
    const value = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
}

export function contrastRatio(background: string, foreground: string): number {
  const bg = luminance(background);
  const fg = luminance(foreground);
  return (Math.max(bg, fg) + 0.05) / (Math.min(bg, fg) + 0.05);
}

// Keep the original palette whenever possible, especially light text on dark backgrounds.
export function readableText(background: string, ...choices: string[]): string {
  for (const choice of choices) {
    if (contrastRatio(background, choice) >= 4.5) return choice;
  }
  return luminance(background) > 0.179 ? "#000000" : "#ffffff";
}

export function blend(base: string, ink: string, amount: number): string {
  const rgb = [1, 3, 5].map((offset) => {
    const channel = (hex: string) => Number.parseInt(hex.slice(offset, offset + 2), 16);
    return Math.round(channel(base) * (1 - amount) + channel(ink) * amount)
      .toString(16)
      .padStart(2, "0");
  });
  return "#" + rgb.join("");
}

// Choose the smallest change to the accent that makes it readable on the
// current surface. Use a fixed color value so WebView and tests agree.
export function readableAccent(background: string, accent: string, ink: string): string {
  for (let n = 0; n <= 10; n++) {
    const tone = blend(accent, ink, n / 10);
    if (contrastRatio(tone, background) >= 4.5) return tone;
  }
  return readableText(background, ink);
}
