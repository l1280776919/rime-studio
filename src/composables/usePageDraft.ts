import { defineStore } from "pinia";
import { computed, onScopeDispose, shallowReactive, watch, type WatchSource } from "vue";
import type { PageKey } from "../navigation";

// KeepAlive retains the draft while another page is active. Only the page key is
// shared, never the text, file contents or model credentials.
export const useDraftStore = defineStore("drafts", () => {
  const pending = shallowReactive(new Map<symbol, PageKey>());
  const dirtyPages = computed(() => [...new Set(pending.values())]);
  return { pending, dirtyPages };
});

export function usePageDraft(page: PageKey, dirty: WatchSource<boolean>) {
  const { pending } = useDraftStore();
  const id = Symbol(page);
  watch(
    dirty,
    (changed) => {
      if (changed) pending.set(id, page);
      else pending.delete(id);
    },
    { immediate: true },
  );
  onScopeDispose(() => pending.delete(id));
}
