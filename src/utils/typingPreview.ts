// 仅用于外观模拟，不访问输入法或用户词库。
const words = new Map<string, string[]>([
  ["zhong", ["中", "种", "重", "众", "终", "钟", "忠", "仲", "衷", "肿", "冢", "盅"]],
  ["women", ["我们", "我门", "我", "握", "窝", "卧", "沃", "蜗", "涡", "喔", "斡", "倭"]],
  ["ni", ["你", "泥", "拟", "呢", "尼"]],
  ["hao", ["好", "号", "毫", "豪", "浩"]],
  ["nihao", ["你好", "拟好", "泥壕"]],
  ["shurufa", ["输入法", "书如发"]],
  ["shuru", ["输入", "熟人", "束缚"]],
  ["ceshi", ["测试", "侧室", "策士", "侧视"]],
  ["rime", ["Rime", "中州韵", "小狼毫", "鼠须管"]],
  ["zhongwen", ["中文", "众文", "中温"]],
  ["wusong", ["雾凇", "武松", "吴淞", "雾松", "雾凇拼音"]],
  ["pinyin", ["拼音", "聘请", "品音"]],
  ["dazi", ["打字", "搭子", "大字"]],
  ["weasel", ["小狼毫", "黄鼠狼", "输入法"]],
  ["xiaohe", ["小鹤", "小鹤双拼", "销核"]],
  ["ziranma", ["自然码", "自然", "孜然"]],
  ["r1234", ["壹仟贰佰叁拾肆元整", "壹仟贰佰叁拾肆", "1234"]],
]);

// WebView 的 CSP 禁用动态脚本。示例计算仅解释四则运算、小数和括号。
function calculate(source: string): number | undefined {
  if (source.length > 128) return;
  const tokens = source.match(/\d+\.?\d*|\.\d+|\S/g) ?? [];
  let pos = 0;
  function atom(): number {
    const token = tokens[pos++];
    if (token === "-") return -atom();
    if (token === "+") return atom();
    if (token === "(") {
      const value = sum();
      return tokens[pos++] === ")" ? value : NaN;
    }
    return Number(token);
  }
  function product() {
    let value = atom();
    while (tokens[pos] === "*" || tokens[pos] === "/") {
      value = tokens[pos++] === "*" ? value * atom() : value / atom();
    }
    return value;
  }
  function sum() {
    let value = product();
    while (tokens[pos] === "+" || tokens[pos] === "-") {
      value = tokens[pos++] === "+" ? value + product() : value - product();
    }
    return value;
  }
  const result = sum();
  if (pos === tokens.length && Number.isFinite(result)) return result;
}

const pad = (n: number) => String(n).padStart(2, "0");

export function previewCandidates(raw: string, now = new Date()): readonly string[] {
  const key = raw.trim().toLowerCase();
  if (!key) return [];
  if (key === "date") {
    const y = now.getFullYear(),
      m = now.getMonth() + 1,
      d = now.getDate();
    return [y + "-" + pad(m) + "-" + pad(d), y + "年" + m + "月" + d + "日", m + "月" + d + "日"];
  }
  if (key === "time") {
    const h = pad(now.getHours()),
      m = pad(now.getMinutes()),
      s = pad(now.getSeconds());
    return [h + ":" + m + ":" + s, h + "时" + m + "分" + s + "秒", h + ":" + m];
  }
  if (key === "week") {
    const day = "日一二三四五六"[now.getDay()];
    return ["星期" + day, "周" + day, "礼拜" + day];
  }
  if (key.startsWith("=")) {
    const result = calculate(key.slice(1));
    return result === undefined ? [raw.trim()] : [String(result), key + " = " + result];
  }
  // Accept syllable boundaries while preserving the original text for unknown input.
  const spelling = key.replace(/[\s'’]+/g, "");
  if (!spelling) return [raw.trim()];
  const exact = words.get(spelling);
  if (exact) return exact;
  for (const [sample, list] of words) {
    if (sample.startsWith(spelling)) return list;
  }
  return [raw.trim()];
}
