import { onScopeDispose, ref } from "vue";
import { api } from "../api";
import type { UserdbEntry } from "../types";
import { formatInvokeError } from "../utils/error";

// 每次查询都要流读当前快照，输入期间合并请求；失效操作不能提交结果或错误。
export function useSnapshotEntries() {
  const filename = ref("");
  const query = ref("");
  const entries = ref<UserdbEntry[]>([]);
  const page = ref(1);
  const pageSize = 50;
  const total = ref(0);
  const loading = ref(false);
  const error = ref("");
  let version = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function invalidate() {
    clearTimeout(timer);
    version++;
  }

  async function load(nextPage = page.value) {
    if (!filename.value) return;
    invalidate();
    const request = version;
    loading.value = true;
    page.value = nextPage;
    error.value = "";
    try {
      const result = await api.listUserdbEntries(
        filename.value,
        pageSize,
        (nextPage - 1) * pageSize,
        query.value.trim() || undefined,
      );
      if (version !== request) return;
      total.value = result.total;
      entries.value = result.entries;
    } catch (reason) {
      if (version !== request) return;
      entries.value = [];
      total.value = 0;
      error.value = formatInvokeError(reason);
    } finally {
      if (version === request) loading.value = false;
    }
  }

  function search(text: string) {
    query.value = text;
    invalidate();
    loading.value = true;
    error.value = "";
    page.value = 1;
    timer = setTimeout(() => void load(1), 240);
  }

  function close() {
    invalidate();
    filename.value = "";
    query.value = "";
    entries.value = [];
    total.value = 0;
    page.value = 1;
    loading.value = false;
    error.value = "";
  }

  function open(name: string) {
    close();
    filename.value = name;
    return load(1);
  }
  onScopeDispose(close);
  return {
    filename,
    query,
    entries,
    page,
    pageSize,
    total,
    loading,
    error,
    open,
    close,
    search,
    load,
  };
}
