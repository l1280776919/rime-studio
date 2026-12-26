import { computed, ref } from "vue";

function fingerprint(value: unknown) {
  return JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(
          Object.keys(item)
            .sort()
            .map((key) => [key, item[key]]),
        )
      : item,
  );
}

// Keep edits from other pages (and external programs) made while a draft was open.
// Arrays such as fuzzy-pinyin pairs are a single setting, never merged by index.
export function mergeSettingEdits<T extends object>(
  saved: T,
  draft: T,
  latest: T,
  describe: (key: string) => string = String,
): T {
  const merged = { ...draft };
  for (const key of Object.keys(latest) as (keyof T)[]) {
    const before = fingerprint(saved[key]);
    const current = fingerprint(latest[key]);
    if (before === current) continue;
    const proposed = fingerprint(draft[key]);
    if (proposed !== before && proposed !== current) {
      throw new Error(
        `设置「${describe(String(key))}」已在其他位置修改。未覆盖磁盘内容，请重新读取后再调整。`,
      );
    }
    merged[key] = latest[key];
  }
  return merged;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// Apply normalization and changes merged from disk without undoing edits typed
// since submission. A list is a single value, even if its order has changed.
function preserveLaterEdits(submitted: unknown, current: unknown, saved: unknown): unknown {
  if (fingerprint(current) === fingerprint(submitted)) return saved;
  if (!isRecord(submitted) || !isRecord(current) || !isRecord(saved)) return current;
  const keys = new Set([...Object.keys(current), ...Object.keys(saved)]);
  return Object.fromEntries(
    [...keys].map((key) => [key, preserveLaterEdits(submitted[key], current[key], saved[key])]),
  );
}

// The form remains editable while saving. Only the exact submitted snapshot is marked saved.
export function useSettingsDocument<T>(
  snapshot: () => T,
  apply: (value: T) => void,
  read: () => Promise<T | undefined>,
  write: (value: T) => Promise<T | undefined>,
) {
  const ready = ref(false);
  const loading = ref(false);
  const saving = ref(false);
  const original = ref(fingerprint(snapshot()));
  const savedValue = ref<string>();
  const dirty = computed(() => ready.value && fingerprint(snapshot()) !== original.value);
  let disposed = false;

  function savedSnapshot(): T {
    return JSON.parse(savedValue.value ?? JSON.stringify(snapshot()));
  }

  function recordSaved(value: T) {
    if (disposed) return;
    original.value = fingerprint(value);
    savedValue.value = JSON.stringify(value);
  }

  function acceptSaved(submitted: T, result: T) {
    if (disposed) return;
    const current = snapshot();
    if (fingerprint(current) === fingerprint(submitted)) apply(result);
    else if (fingerprint(submitted) !== fingerprint(result))
      apply(preserveLaterEdits(submitted, current, result) as T);
    recordSaved(result);
  }

  async function load() {
    if (disposed || loading.value || saving.value || dirty.value) return false;
    const before = fingerprint(snapshot());
    loading.value = true;
    try {
      const value = await read();
      if (disposed || value === undefined || fingerprint(snapshot()) !== before) return false;
      apply(value);
      recordSaved(snapshot());
      ready.value = true;
      return true;
    } finally {
      loading.value = false;
    }
  }

  async function save() {
    if (disposed || !ready.value || loading.value || saving.value) return false;
    const submitted = JSON.stringify(snapshot());
    const value: T = JSON.parse(submitted);
    saving.value = true;
    try {
      const result = await write(value);
      if (disposed || result === undefined) return false;
      acceptSaved(value, result);
      return true;
    } finally {
      saving.value = false;
    }
  }

  function dispose() {
    disposed = true;
  }
  function reset() {
    if (disposed || loading.value || saving.value || savedValue.value === undefined) return false;
    apply(JSON.parse(savedValue.value));
    return true;
  }
  function field(value: unknown, path: string) {
    const keys = path.split(".");
    let parent = value;
    for (const key of keys.slice(0, -1)) {
      if (
        !parent ||
        typeof parent !== "object" ||
        !Object.hasOwn(parent, key) ||
        ["__proto__", "constructor", "prototype"].includes(key)
      )
        return;
      parent = (parent as Record<string, unknown>)[key];
    }
    const key = keys[keys.length - 1];
    if (
      !parent ||
      typeof parent !== "object" ||
      !Object.hasOwn(parent, key) ||
      ["__proto__", "constructor", "prototype"].includes(key)
    )
      return;
    return { parent: parent as Record<string, unknown>, key };
  }
  function isChanged(path: string) {
    if (!ready.value || !savedValue.value) return false;
    const current = field(snapshot(), path);
    const baseline = field(JSON.parse(savedValue.value), path);
    return Boolean(
      current &&
      baseline &&
      fingerprint(current.parent[current.key]) !== fingerprint(baseline.parent[baseline.key]),
    );
  }
  function resetFields(paths: string[]) {
    if (disposed || loading.value || saving.value || !savedValue.value) return false;
    const current = JSON.parse(JSON.stringify(snapshot()));
    const baseline = JSON.parse(savedValue.value);
    const fields = paths.map((path) => ({
      current: field(current, path),
      baseline: field(baseline, path),
    }));
    if (!fields.length || fields.some((item) => !item.current || !item.baseline)) return false;
    for (const item of fields)
      item.current!.parent[item.current!.key] = item.baseline!.parent[item.baseline!.key];
    apply(current);
    return true;
  }
  return {
    ready,
    loading,
    saving,
    dirty,
    load,
    save,
    reset,
    isChanged,
    resetFields,
    dispose,
    savedSnapshot,
    acceptSaved,
  };
}
