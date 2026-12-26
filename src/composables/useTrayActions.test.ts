import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { effectScope, nextTick } from "vue";
import { useStudioStore } from "../stores/studio";
import { useDraftStore } from "./usePageDraft";
import { useTrayActions } from "./useTrayActions";

type Handler = (event: { payload: string }) => void;
const calls = vi.hoisted(() => ({
  mount: vi.fn<() => Promise<void>>(),
  unmount: vi.fn<() => void>(),
  listen: vi.fn<(name: string, handler: Handler) => Promise<() => void>>(),
  unlisten: vi.fn(),
  setTrayState: vi.fn(),
  exitStudio: vi.fn(),
  confirm: vi.fn(),
  info: vi.fn(),
  error: vi.fn(),
}));
vi.mock("vue", async (importOriginal) => ({
  ...(await importOriginal<typeof import("vue")>()),
  onMounted: (callback: () => Promise<void>) => calls.mount.mockImplementation(callback),
  onBeforeUnmount: (callback: () => void) => calls.unmount.mockImplementation(callback),
}));
vi.mock("../api", () => ({ api: calls }));
vi.mock("@tauri-apps/api/event", () => ({ listen: calls.listen }));
vi.mock("element-plus", () => ({ ElMessage: calls, ElMessageBox: calls }));

let scope = effectScope();
beforeEach(() => {
  vi.resetAllMocks();
  setActivePinia(createPinia());
  scope = effectScope();
  calls.listen.mockResolvedValue(calls.unlisten);
  calls.setTrayState.mockResolvedValue(undefined);
  calls.exitStudio.mockResolvedValue(undefined);
  scope.run(useTrayActions);
});
afterEach(() => {
  scope.stop();
  vi.restoreAllMocks();
});
function send(action: string) {
  calls.listen.mock.calls[0][1]({ payload: action });
}

it("only sends guard flags and asks once before discarding drafts", async () => {
  await calls.mount();
  await nextTick();
  expect(calls.setTrayState).toHaveBeenCalledWith(true, false);
  const drafts = useDraftStore();
  drafts.pending.set(Symbol(), "phrases");
  drafts.pending.set(Symbol(), "quick");
  await nextTick();
  expect(calls.setTrayState).toHaveBeenLastCalledWith(true, true);
  calls.confirm.mockRejectedValueOnce("cancel").mockResolvedValueOnce("confirm");
  send("quit");
  send("quit");
  await nextTick();
  expect(calls.confirm).toHaveBeenCalledOnce();
  expect(calls.confirm.mock.calls[0][0]).toContain("自定义短语、快速设置");
  expect(calls.exitStudio).not.toHaveBeenCalled();
  send("quit");
  await nextTick();
  expect(calls.exitStudio).toHaveBeenCalledOnce();
  drafts.pending.clear();
  await nextTick();
  expect(calls.setTrayState).toHaveBeenLastCalledWith(true, false);
  calls.unmount();
  expect(calls.unlisten).toHaveBeenCalledOnce();
  expect(calls.setTrayState).toHaveBeenLastCalledWith(false, false);
  send("quit");
  expect(calls.exitStudio).toHaveBeenCalledOnce();
});

it("routes actions through the shared write guard and rechecks it after confirmation", async () => {
  const store = useStudioStore();
  const deploy = vi.spyOn(store, "deploy").mockResolvedValue(undefined);
  const sync = vi.spyOn(store, "syncUserdb").mockResolvedValue(true);
  const restart = vi.spyOn(store, "restartWeaselServer").mockResolvedValue(undefined);
  await calls.mount();
  send("deploy");
  send("sync");
  send("restart");
  useDraftStore().pending.set(Symbol(), "editor");
  calls.confirm.mockResolvedValue("confirm");
  send("quit");
  store.backingUp = true;
  await nextTick();
  send("quit");
  send("deploy");
  send("sync");
  send("restart");
  expect(calls.exitStudio).not.toHaveBeenCalled();
  expect(calls.info).toHaveBeenCalled();
  expect(deploy).toHaveBeenCalledOnce();
  expect(sync).toHaveBeenCalledOnce();
  expect(restart).toHaveBeenCalledOnce();
  calls.unmount();
});

it("releases a listener that finished connecting after unmount", async () => {
  const connecting = calls.mount();
  calls.unmount();
  await connecting;
  expect(calls.unlisten).toHaveBeenCalledOnce();
  expect(calls.setTrayState).not.toHaveBeenCalled();
});
