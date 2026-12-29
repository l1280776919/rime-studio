import { computed, ref, watch } from "vue";
import { previewCandidates } from "../utils/typingPreview";

// Keep a single absolute cursor so arrow navigation and paging cannot diverge.
export function useCandidatePages(
  input: () => string,
  size: () => number | undefined,
  emoji: () => boolean = () => false,
) {
  const cursor = ref(0);
  const pageSize = computed(() => Math.max(1, Math.floor(size() ?? 7) || 1));
  const words = computed(() => {
    const list = previewCandidates(input());
    if (list[0] !== "我们" || !emoji()) return list;
    return ["我们 😊", ...list.slice(1)];
  });
  const page = computed(() => Math.floor(cursor.value / pageSize.value));
  const pageCount = computed(() => Math.ceil(words.value.length / pageSize.value));
  const selected = computed(() => cursor.value % pageSize.value);
  const candidates = computed(() => {
    const start = page.value * pageSize.value;
    return words.value.slice(start, start + pageSize.value);
  });
  function reset() {
    cursor.value = 0;
  }
  function move(delta: -1 | 1) {
    const target = cursor.value + delta;
    if (target >= 0 && target < words.value.length) cursor.value = target;
  }
  function turn(delta: -1 | 1) {
    const target = page.value + delta;
    if (target < 0 || target >= pageCount.value) return false;
    cursor.value = target * pageSize.value;
    return true;
  }
  watch([input, pageSize], reset, { flush: "sync" });
  return { candidates, selected, page, pageCount, reset, move, turn };
}
