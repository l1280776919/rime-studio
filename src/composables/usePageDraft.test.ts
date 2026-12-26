import { createPinia, setActivePinia } from "pinia";
import { effectScope, nextTick, ref } from "vue";
import { expect, it } from "vitest";
import { useDraftStore, usePageDraft } from "./usePageDraft";

it("keeps the page marked until its last dirty editor is saved or disposed", async () => {
  setActivePinia(createPinia());
  const drafts = useDraftStore();
  const quick = ref(true);
  const lua = ref(true);
  const left = effectScope();
  const right = effectScope();
  left.run(() => {
    usePageDraft("quick", quick);
    usePageDraft("quick", lua);
  });
  right.run(() => usePageDraft("phrases", () => true));
  expect(drafts.dirtyPages).toEqual(["quick", "phrases"]);
  quick.value = false;
  await nextTick();
  expect(drafts.dirtyPages).toEqual(["quick", "phrases"]);
  lua.value = false;
  await nextTick();
  expect(drafts.dirtyPages).toEqual(["phrases"]);
  right.stop();
  left.stop();
  expect(drafts.dirtyPages).toEqual([]);
});
