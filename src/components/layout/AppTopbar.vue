<script setup lang="ts">
import { defineAsyncComponent, onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { Refresh, Search, SwitchButton, Upload } from "@element-plus/icons-vue";
import TypingSandbox from "../common/TypingSandbox.vue";
const AppCommandPalette = defineAsyncComponent(() => import("./AppCommandPalette.vue"));

const props = defineProps<{
  pageTitle: string;
  pendingDeploy: boolean;
  scanning: boolean;
  hasDeployer: boolean;
  deploying: boolean;
  restartingServer: boolean;
  busy: boolean;
}>();

const emit = defineEmits<{
  refresh: [];
  deploy: [];
  restartServer: [];
  navigate: [key: string];
  createBackup: [];
  previewTheme: [name: string];
  navigateSetting: [id: string];
}>();

const showPalette = ref(false);
const paletteMounted = ref(false);
let disposed = false;
const isMaximized = ref(false);
let unlistenResize: UnlistenFn | undefined;

async function syncMaximizedState() {
  try {
    isMaximized.value = await getCurrentWindow().isMaximized();
  } catch {
    // Ignore outside Tauri runtime (e.g. unit tests / browser preview)
  }
}

async function minimizeWindow() {
  try {
    await getCurrentWindow().minimize();
  } catch {
    /* noop */
  }
}

async function toggleMaximizeWindow() {
  try {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    isMaximized.value = await win.isMaximized();
  } catch {
    /* noop */
  }
}

async function closeWindow() {
  try {
    await getCurrentWindow().close();
  } catch {
    /* noop */
  }
}

function openCommandPalette() {
  paletteMounted.value = true;
  showPalette.value = true;
}

function handleGlobalKeydown(e: KeyboardEvent) {
  if (e.defaultPrevented || e.isComposing || e.keyCode === 229 || e.altKey) return;
  const modifier = e.ctrlKey || e.metaKey;
  const inDialog =
    e.target instanceof HTMLElement && e.target.closest(".el-dialog, .el-message-box, .el-drawer");
  if (e.key === "F5" || (modifier && e.key.toLowerCase() === "r")) {
    // 刷新环境即可，避免 WebView 整页重载丢失草稿。
    e.preventDefault();
    if (!e.repeat && !inDialog && !props.scanning && !props.busy) emit("refresh");
    return;
  }
  if (!showPalette.value && inDialog) return;
  if (modifier && !e.shiftKey && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (e.repeat) return;
    if (showPalette.value) showPalette.value = false;
    else openCommandPalette();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", handleGlobalKeydown, true);
  await syncMaximizedState();
  try {
    const unlisten = await getCurrentWindow().onResized(() => {
      void syncMaximizedState();
    });
    if (disposed) unlisten();
    else unlistenResize = unlisten;
  } catch {
    /* noop */
  }
});

onBeforeUnmount(() => {
  disposed = true;
  window.removeEventListener("keydown", handleGlobalKeydown, true);
  unlistenResize?.();
});
</script>

<template>
  <header class="topbar" data-tauri-drag-region>
    <h1 class="title-text" data-tauri-drag-region>{{ pageTitle }}</h1>

    <button
      type="button"
      class="command-pill"
      aria-label="打开快捷命令（Ctrl+K）"
      aria-haspopup="dialog"
      :aria-expanded="showPalette"
      title="搜索页面、设置、操作和配色 (Ctrl+K)"
      @click="openCommandPalette"
    >
      <el-icon :size="15"><Search /></el-icon>
      <span>搜索功能</span>
      <kbd>Ctrl+K</kbd>
    </button>

    <div class="toolbar-actions" role="group" aria-label="输入与部署">
      <TypingSandbox compact />
      <span class="separator" aria-hidden="true" />
      <el-button
        :loading="scanning"
        :icon="Refresh"
        text
        class="icon-action"
        title="重新扫描 Rime 环境 (F5)"
        aria-label="刷新 Rime 状态"
        :disabled="scanning || busy"
        @click="$emit('refresh')"
      />
      <el-button
        :disabled="!hasDeployer || busy"
        :loading="restartingServer"
        :icon="SwitchButton"
        text
        class="icon-action"
        :title="hasDeployer ? '重启小狼毫服务' : '未找到小狼毫部署工具'"
        aria-label="重启小狼毫服务"
        @click="$emit('restartServer')"
      />
      <el-button
        type="primary"
        :disabled="!hasDeployer || busy"
        :loading="deploying"
        :icon="Upload"
        class="deploy-btn"
        :title="
          !hasDeployer
            ? '请在概览中检查小狼毫安装路径'
            : '只部署已保存到文件的配置，不包含未保存的草稿'
        "
        @click="$emit('deploy')"
      >
        {{ deploying ? "正在部署" : pendingDeploy ? "部署更改" : "部署已保存配置" }}
      </el-button>
    </div>

    <div class="window-controls" role="group" aria-label="窗口控制">
      <button
        type="button"
        class="win-ctrl-btn"
        title="最小化"
        aria-label="最小化"
        @click="minimizeWindow"
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path d="M1.5 6h9" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
        </svg>
      </button>
      <button
        type="button"
        class="win-ctrl-btn"
        :title="isMaximized ? '向下还原' : '最大化'"
        :aria-label="isMaximized ? '向下还原' : '最大化'"
        @click="toggleMaximizeWindow"
      >
        <svg v-if="isMaximized" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path
            d="M3.5 2.5h6v6M2 4.5h5.5V10H2z"
            fill="none"
            stroke="currentColor"
            stroke-width="1.25"
          />
        </svg>
        <svg v-else width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <rect
            x="2"
            y="2"
            width="8"
            height="8"
            rx="1"
            fill="none"
            stroke="currentColor"
            stroke-width="1.25"
          />
        </svg>
      </button>
      <button
        type="button"
        class="win-ctrl-btn win-ctrl-close"
        title="隐藏到系统托盘"
        aria-label="关闭并隐藏到系统托盘"
        @click="closeWindow"
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path
            d="M2.5 2.5l7 7M9.5 2.5l-7 7"
            stroke="currentColor"
            stroke-width="1.35"
            stroke-linecap="round"
          />
        </svg>
      </button>
    </div>

    <AppCommandPalette
      v-if="paletteMounted"
      v-model:visible="showPalette"
      :busy="busy"
      :has-deployer="hasDeployer"
      @preview-theme="emit('previewTheme', $event)"
      @navigate-setting="emit('navigateSetting', $event)"
      @navigate="emit('navigate', $event)"
      @deploy="emit('deploy')"
      @restart-server="emit('restartServer')"
      @create-backup="emit('createBackup')"
    />
  </header>
</template>

<style scoped>
.topbar {
  display: flex;
  align-items: center;
  flex: none;
  height: 60px;
  margin: 0 calc(-1 * var(--workspace-gap)) 14px;
  padding-left: var(--workspace-gap);
  gap: clamp(10px, 1.5vw, 24px);
  border-bottom: 1px solid var(--color-line-soft);
  background: var(--color-surface);
  user-select: none;
}
.title-text {
  margin: 0;
  min-width: 5em;
  letter-spacing: -0.02em;
  color: var(--ink-900);
  font-size: 17px;
  font-weight: 650;
  white-space: nowrap;
}
.command-pill {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 8px 0 10px;
  height: 32px;
  min-width: 144px;
  flex: 1;
  max-width: 280px;
  background: var(--workspace-bg);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-sm);
  color: var(--ink-500);
  font-size: 13px;
  cursor: text;
}
.command-pill:hover {
  border-color: var(--brand-400);
  color: var(--ink-900);
}
.command-pill kbd {
  margin-left: auto;
  font: 11px/18px var(--font-mono);
  background: var(--color-surface);
  border: 1px solid var(--color-line);
  border-radius: 4px;
  padding-inline: 4px;
}
.toolbar-actions,
.window-controls {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}
.toolbar-actions {
  margin-left: auto;
  gap: 4px;
}
.toolbar-actions .el-button {
  margin-left: 0;
}
.separator {
  height: 19px;
  width: 1px;
  background: var(--color-line);
  margin-inline: 4px;
}
.icon-action {
  width: 32px;
  padding-inline: 0;
  font-size: 16px;
  color: var(--ink-700);
}
.toolbar-actions .deploy-btn {
  font-size: 13px;
  padding-inline: 13px;
  margin-left: 5px;
  font-weight: 600;
}
.window-controls {
  align-self: flex-start;
  margin-left: 2px;
}
.win-ctrl-btn {
  display: grid;
  place-items: center;
  width: 42px;
  height: 36px;
  border: 0;
  background: transparent;
  color: var(--ink-600);
  transition:
    background var(--transition-fast),
    color var(--transition-fast);
}
.win-ctrl-btn:hover {
  background: var(--color-surface-hover);
  color: var(--ink-900);
}
.win-ctrl-close:hover {
  background: #c42b1c;
  color: white;
}
.win-ctrl-btn:focus-visible {
  outline-offset: -3px;
}
@media (max-width: 1140px) {
  .topbar {
    gap: 11px;
  }
  .win-ctrl-btn {
    width: 38px;
  }
}
@media (max-height: 725px) {
  .topbar {
    height: 52px;
    margin-bottom: 10px;
  }
}
</style>
