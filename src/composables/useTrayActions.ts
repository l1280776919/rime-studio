import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api } from "../api";
import { pages } from "../navigation";
import { useStudioStore } from "../stores/studio";
import { formatInvokeError } from "../utils/error";
import { useDraftStore } from "./usePageDraft";

export function useTrayActions() {
  const store = useStudioStore();
  const drafts = useDraftStore();
  const connected = ref(false);
  const guarded = computed(() => store.mutationBusy || drafts.dirtyPages.length > 0);
  let unlisten: UnlistenFn | undefined;
  let disposed = false;
  let confirming = false;

  async function onAction(action: string) {
    if (disposed || confirming) return;
    if (store.mutationBusy) {
      ElMessage.info("请等待当前操作完成后再试");
      return;
    }
    if (action === "deploy") return store.deploy();
    if (action === "restart") return store.restartWeaselServer();
    if (action === "sync") return store.syncUserdb();
    if (action !== "quit") return;

    confirming = true;
    try {
      if (drafts.dirtyPages.length) {
        const names = drafts.dirtyPages.map((key) => pages[key].label).join("、");
        try {
          await ElMessageBox.confirm(
            `${names}有未保存的修改。退出后这些修改将丢失。`,
            "退出 Rime Studio？",
            {
              type: "warning",
              confirmButtonText: "放弃修改并退出",
              cancelButtonText: "继续编辑",
              closeOnClickModal: false,
              closeOnHashChange: false,
            },
          );
        } catch {
          return;
        }
      }
      if (!disposed && !store.mutationBusy) await api.exitStudio();
    } catch (reason) {
      ElMessage.error(formatInvokeError(reason));
    } finally {
      confirming = false;
    }
  }

  // Only send booleans to the native tray. Never pass draft contents through events.
  watch([connected, guarded], ([active, protect]) => {
    if (active)
      void api
        .setTrayState(true, protect)
        .catch((error) => ElMessage.error(formatInvokeError(error)));
  });
  onMounted(async () => {
    try {
      const stop = await listen<string>("studio-tray-action", ({ payload }) => {
        void onAction(payload);
      });
      if (disposed) stop();
      else {
        unlisten = stop;
        connected.value = true;
      }
    } catch {
      // The native tray remains available if the event bridge could not start.
    }
  });
  onBeforeUnmount(() => {
    disposed = true;
    unlisten?.();
    if (connected.value) void api.setTrayState(false, false).catch(() => {});
  });
}
