import type { PhraseEntry } from "../types";

export function phraseKey(entry: PhraseEntry) {
  return JSON.stringify([entry.text, entry.code]);
}

export function countDuplicatePhrases(phrases: PhraseEntry[]) {
  const seen = new Set<string>();
  let duplicates = 0;
  for (const phrase of phrases) {
    const key = phraseKey(phrase);
    if (!phrase.text.trim()) continue;
    if (seen.has(key)) {
      duplicates++;
    } else {
      seen.add(key);
    }
  }
  return duplicates;
}

export function dedupePhrases(phrases: PhraseEntry[]) {
  const byKey = new Map<string, PhraseEntry>();
  for (const phrase of phrases) {
    const key = phraseKey(phrase);
    if (!phrase.text.trim()) continue;
    const current = byKey.get(key);
    if (!current || phrase.weight > current.weight) {
      byKey.set(key, { ...phrase });
    }
  }
  return Array.from(byKey.values());
}

export function paginateItems<T>(items: T[], page: number, pageSize: number) {
  const size = Math.max(1, pageSize);
  const totalPages = Math.max(1, Math.ceil(items.length / size) || 1);
  const current = Math.min(Math.max(1, page), totalPages);
  const start = (current - 1) * size;
  return {
    page: current,
    totalPages,
    items: items.slice(start, start + size),
  };
}

export function phraseValidationError(entry: PhraseEntry) {
  const text = entry.text.trim().replace(/^\uFEFF/, "");
  if (!text) return "请填写短语内容";
  if (text.startsWith("#") || text === "---" || text === "...")
    return "短语不能以 # 开头或使用文件标记 --- 和 ...";
  if (/[\t\r\n\0]/.test(entry.text + entry.code)) return "短语和编码不能含制表符、换行或空字符";
  if (!Number.isInteger(entry.weight) || entry.weight < -2147483648 || entry.weight > 2147483647)
    return "权重必须是 -2147483648 至 2147483647 之间的整数";
}

export function isValidPhrase(entry: PhraseEntry) {
  return !phraseValidationError(entry);
}

export function previewPhraseImport(contents: string) {
  const entries: PhraseEntry[] = [];
  const issues: { line: number; reason: string }[] = [];
  let invalid = 0;
  let ignored = 0;
  const lines = contents.replace(/^\uFEFF+/, "").split(/\r\n?|\n/);
  if (lines.at(-1) === "") lines.pop();
  for (const [index, line] of lines.entries()) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#") || trimmed === "---" || trimmed === "...") {
      ignored++;
      continue;
    }
    // Preserve spaces and empty codes in delimited rows. The fourth column is already an error.
    const parts = line.includes("\t")
      ? line.split("\t", 4)
      : line.includes(",")
        ? line.split(",", 4)
        : trimmed.split(/\s+/, 4);
    const weight = parts[2]?.trim() || "1";
    const entry = {
      text: parts[0],
      code: parts[1] ?? "",
      weight: /^[+-]?\d+$/.test(weight) ? Number(weight) : NaN,
    };
    const reason =
      parts.length > 3
        ? "列数超过 3 列，短语中有空格或逗号时请用 Tab 分隔"
        : phraseValidationError(entry);
    if (reason) {
      invalid++;
      // Keep the preview bounded even for a large malformed paste.
      if (issues.length < 3) issues.push({ line: index + 1, reason });
    } else {
      entries.push(entry);
    }
  }
  return { entries, invalid, ignored, issues };
}

export function parsePhraseImport(contents: string): PhraseEntry[] {
  return previewPhraseImport(contents).entries;
}

export function importPhrases(current: PhraseEntry[], incoming: PhraseEntry[], dedupe: boolean) {
  // Passing each row as a push argument can exceed the JavaScript engine's argument limit.
  const combined = current.concat(incoming);
  return dedupe ? dedupePhrases(combined) : combined;
}
