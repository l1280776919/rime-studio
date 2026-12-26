import { computed, ref, shallowRef } from "vue";
import type { FileRevision } from "../utils/fileConflict";
import type { PhraseEntry } from "../types";

function snapshotPhrases(entries: PhraseEntry[]) {
  return entries.map(({ text, code, weight }) => ({ text, code, weight }));
}

function samePhrases(current: PhraseEntry[], saved: PhraseEntry[]) {
  return (
    current.length === saved.length &&
    current.every((entry, index) => {
      const other = saved[index];
      return (
        entry.text === other.text && entry.code === other.code && entry.weight === other.weight
      );
    })
  );
}

export function usePhraseDocument(
  read: () => Promise<
    PhraseEntry[] | { entries: PhraseEntry[]; revision: FileRevision } | undefined
  >,
  write: (
    entries: PhraseEntry[],
    expected: FileRevision,
  ) => Promise<
    | boolean
    | { saved: FileRevision }
    | { reload: PhraseEntry[]; revision: FileRevision }
    | undefined
  >,
) {
  const entries = ref<PhraseEntry[]>([]);
  const loading = ref(false);
  const saving = ref(false);
  const ready = ref(false);
  const original = shallowRef<PhraseEntry[]>([]);
  const dirty = computed(() => ready.value && !samePhrases(entries.value, original.value));
  let version = 0;
  let revision: FileRevision = { content: null };

  async function load() {
    if (saving.value) return false;
    const request = ++version;
    loading.value = true;
    try {
      const result = await read();
      if (request !== version || result === undefined) return false;
      // Commit rows and revision together only for the accepted read request.
      const rows = Array.isArray(result) ? result : result.entries;
      entries.value = rows;
      revision = Array.isArray(result) ? { content: null } : result.revision;
      original.value = snapshotPhrases(rows);
      ready.value = true;
      return true;
    } finally {
      if (request === version) loading.value = false;
    }
  }

  async function save() {
    if (!ready.value || loading.value || saving.value) return false;
    const snapshot = snapshotPhrases(entries.value);
    saving.value = true;
    try {
      const result = await write(snapshot, revision);
      if (!result) return false;
      if (typeof result === "object" && "reload" in result) {
        revision = result.revision;
        original.value = snapshotPhrases(result.reload);
        if (samePhrases(entries.value, snapshot)) entries.value = result.reload;
        return false;
      }
      if (typeof result === "object" && "saved" in result) revision = result.saved;
      original.value = snapshot;
      return true;
    } finally {
      saving.value = false;
    }
  }

  function cancelLoad() {
    ++version;
    loading.value = false;
  }

  function reset() {
    if (!ready.value || loading.value || saving.value) return false;
    entries.value = snapshotPhrases(original.value);
    return true;
  }

  return { entries, loading, saving, ready, dirty, load, save, reset, cancelLoad };
}
