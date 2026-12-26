import { onActivated, onBeforeUnmount, onDeactivated, onMounted } from "vue";

export function useSaveShortcut(save: () => unknown) {
  let active = true;
  function onKey(event: KeyboardEvent) {
    if (
      !active ||
      event.defaultPrevented ||
      event.isComposing ||
      event.keyCode === 229 ||
      event.altKey
    )
      return;
    if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "s") return;
    event.preventDefault();
    if (
      event.repeat ||
      (event.target instanceof Element &&
        event.target.closest(".el-dialog, .el-message-box, .el-drawer, .palette-overlay"))
    )
      return;
    void save();
  }
  onMounted(() => window.addEventListener("keydown", onKey));
  onActivated(() => {
    active = true;
  });
  onDeactivated(() => {
    active = false;
  });
  onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
}
