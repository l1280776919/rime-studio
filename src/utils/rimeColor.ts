/** Weasel COLORREF is 0xBBGGRR (and optionally 0xAABBGGRR). CSS wants #RRGGBB. */

export function rimeToCssColor(value?: string, fallback = "#000000"): string {
  if (!value) return fallback;
  const cleaned = value.trim();
  if (cleaned.startsWith("#")) {
    if (/^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$/.test(cleaned)) return cleaned;
    if (/^#[0-9A-Fa-f]{3}$/.test(cleaned)) {
      const [, r, g, b] = cleaned;
      return `#${r}${r}${g}${g}${b}${b}`;
    }
    return fallback;
  }

  const hex = cleaned.replace(/^0x/i, "");
  if (!/^[0-9A-Fa-f]{6}$/.test(hex) && !/^[0-9A-Fa-f]{8}$/.test(hex)) {
    return fallback;
  }

  const bgr = hex.slice(-6).toUpperCase();
  const rgb = `${bgr.slice(4, 6)}${bgr.slice(2, 4)}${bgr.slice(0, 2)}`;
  if (hex.length === 8) {
    const alpha = hex.slice(0, 2).toUpperCase();
    if (alpha !== "FF") {
      const a = Number.parseInt(alpha, 16) / 255;
      const r = Number.parseInt(rgb.slice(0, 2), 16);
      const g = Number.parseInt(rgb.slice(2, 4), 16);
      const b = Number.parseInt(rgb.slice(4, 6), 16);
      return `rgba(${r}, ${g}, ${b}, ${Number.isFinite(a) ? a.toFixed(3) : 1})`;
    }
  }
  return `#${rgb}`;
}

export function cssToRimeColor(value: string): string {
  const n = value.trim().replace(/^#/, "").toUpperCase();
  if (!/^[0-9A-F]{6}([0-9A-F]{2})?$/.test(n)) return "0x000000";
  const alpha = n.slice(6);
  return `0x${alpha === "FF" ? "" : alpha}${n.slice(4, 6)}${n.slice(2, 4)}${n.slice(0, 2)}`;
}

export function cssFontFamily(face?: string): string {
  const trimmed = face?.trim();
  if (!trimmed) return "var(--font-sans)";
  // Weasel allows code-point ranges and style suffixes after the family.
  // A range-limited emoji face must not take precedence over the text font.
  const families = trimmed
    .split(",")
    .map((part) => part.trim())
    .filter((part) => !/:[a-f\d]+:[a-f\d]+$/i.test(part))
    .map((part) =>
      part
        .split(":")[0]
        .trim()
        .replace(/["'\\]/g, ""),
    )
    .filter(Boolean)
    .map((name) => (/[\s\d]/.test(name) ? '"' + name + '"' : name));
  return [...new Set(families)].join(", ") || "var(--font-sans)";
}

export function formatCandidateLabel(
  format: string | undefined,
  index: number,
  text: string,
  comment = "",
) {
  const template = format?.trim() || "%c. %@";
  const digit = String((index + 1) % 10);
  // Substitute tokens once. Candidate text can itself contain "%s" or "$&".
  const parts = template
    .split(/(%[@cs])/)
    .filter(Boolean)
    .map((token) => ({
      label: token !== "%@",
      text: token === "%@" ? text : token === "%c" ? digit : token === "%s" ? comment : token,
    }));
  return { label: `${digit}.`, text: parts.map((part) => part.text).join(""), comment, parts };
}
