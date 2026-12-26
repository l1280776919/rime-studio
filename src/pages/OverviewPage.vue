<script setup lang="ts">
import { computed, defineAsyncComponent, onDeactivated, onMounted, onUnmounted, ref } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowDown,
  ArrowRight,
  Brush,
  Clock,
  Collection,
  Download,
  Files,
  FolderAdd,
  Refresh,
  Search,
  Setting,
  Warning,
} from "@element-plus/icons-vue";
import { api } from "../api";
import { presets } from "../appearance/schemes";
import EnvironmentDiagnostics from "../components/common/EnvironmentDiagnostics.vue";
import { confirmSchemaDeployment } from "../composables/confirmSchemaDeployment";
import { useConfigReload } from "../composables/useConfigReload";
import { useQuickSettings } from "../composables/useQuickSettings";
import { useStudioStore } from "../stores/studio";
import { formatBytes } from "../utils";
import { previewCandidates } from "../utils/typingPreview";
import { formatInvokeError } from "../utils/error";

const OverviewDetails = defineAsyncComponent(
  () => import("../components/overview/OverviewDetails.vue"),
);
const emit = defineEmits<{ saved: []; deploy: []; navigate: [key: string] }>();
const studio = useStudioStore();
const { form, iceSettings, schemas, hasRimeIce, document, error } = useQuickSettings(
  () => studio.env,
);
const { ready, saving, loading } = document;
const schema = computed(() => schemas.value.find((item) => item.id === form.schema_id));
const theme = computed(
  () =>
    presets.find((item) => item.name === studio.env?.theme_name)?.label ||
    studio.env?.theme_name ||
    "系统默认",
);
const foundFiles = computed(
  () => studio.env?.custom_files.filter((file) => file.exists).length ?? 0,
);
const locked = computed(
  () => !ready.value || loading.value || studio.mutationBusy || saving.value || !!studio.scanError,
);
const sample = ref("");
const candidates = computed(() => {
  const result = previewCandidates(sample.value.trim() || "women").slice(
    0,
    Math.max(1, Math.min(12, form.page_size)),
  );
  if (result[0] === "我们" && hasRimeIce.value && iceSettings.emoji) result[0] = "我们 😊";
  return result;
});
const sizes = computed(() => [...new Set([5, 7, 9, 10, form.page_size])].sort((a, b) => a - b));
const switches = [
  { key: "emoji", label: "Emoji 表情联想" },
  { key: "traditionalization", label: "简繁转换" },
  { key: "ascii_punct", label: "英文半角标点" },
  { key: "full_shape", label: "全角字符" },
  { key: "fuzzy_pinyin", label: "模糊音" },
  { key: "search_single_char", label: "辅码单字优先" },
] as const;

const showDetails = ref(false);
const detailsMounted = ref(false);
const tab = ref<"files" | "userdb" | "backups">("files");
function inspect(section: typeof tab.value) {
  detailsMounted.value = true;
  tab.value = section;
  showDetails.value = true;
}

function loadSettings() {
  if (studio.hasDeployer) void document.load();
}
onMounted(loadSettings);
useConfigReload(() => studio.env, loadSettings);
onDeactivated(() => {
  showDetails.value = false;
  sample.value = "";
});

async function autoSave() {
  if (!document.dirty.value || locked.value) return;
  const schemaChanged = document.isChanged("quick.schema_id");
  if (!(await document.save())) {
    // 概览是即时保存的开关；失败时恢复上次确认的状态，避免误以为已写入。
    document.reset();
    await document.load();
    return;
  }
  emit("saved");
  if (schemaChanged && (await confirmSchemaDeployment(studio.hasDeployer))) emit("deploy");
}

function chooseSchema(id: string) {
  if (locked.value || id === form.schema_id) return;
  form.schema_id = id;
  void autoSave();
}

async function openDownloadPage() {
  try {
    await openUrl("https://rime.im/download/");
  } catch (reason) {
    ElMessage.error(formatInvokeError(reason));
  }
}

const downloadingRime = ref(false);
const downloadStatus = ref("");
const downloadError = ref("");
const downloadPercent = ref<number>();
let stopInstallerProgress: UnlistenFn | undefined;
let disposed = false;

onUnmounted(() => {
  document.dispose();
  disposed = true;
  stopInstallerProgress?.();
  stopInstallerProgress = undefined;
});

async function specifyDeployer() {
  try {
    const { value } = await ElMessageBox.prompt(
      "填写已安装的小狼毫目录中的 WeaselDeployer.exe 完整路径。可在开始菜单的重新部署快捷方式属性中查看目标。",
      "指定小狼毫安装路径",
      {
        inputPlaceholder: "D:\\Rime\\weasel-0.17.4\\WeaselDeployer.exe",
        confirmButtonText: "保存并重新扫描",
        cancelButtonText: "取消",
      },
    );
    await api.setWeaselDeployer(value);
    ElMessage.success("已保存小狼毫路径");
    await studio.loadEnvironment();
  } catch (error) {
    if (error !== "cancel" && error !== "close") {
      ElMessage.error(`保存小狼毫路径失败: ${String(error)}`);
    }
  }
}

async function autoDownloadAndInstall() {
  if (downloadingRime.value) return;
  downloadingRime.value = true;
  downloadStatus.value = "正在获取安装包...";
  downloadError.value = "";
  downloadPercent.value = undefined;
  try {
    stopInstallerProgress = await listen<{
      stage: string;
      downloaded_bytes: number;
      total_bytes: number | null;
      percent: number | null;
    }>("rime-installer-progress", ({ payload }) => {
      downloadPercent.value = payload.percent ?? undefined;
      downloadStatus.value =
        payload.downloaded_bytes > 0
          ? `${payload.stage} ${formatBytes(payload.downloaded_bytes)}${payload.total_bytes ? ` / ${formatBytes(payload.total_bytes)}` : ""}`
          : payload.stage;
    }).catch(() => undefined);
    if (disposed) return;
    const result = await api.downloadRimeInstaller();
    if (disposed) return;
    if (!result.success || !result.installer_path) {
      downloadError.value = result.message || "下载失败，请使用官网手动下载";
      return;
    }
    downloadStatus.value = "正在启动安装程序，请确认管理员授权...";
    await api.launchRimeInstaller(result.installer_path);
    ElMessage.success("安装程序已启动，安装完成后请点击重新扫描");
  } catch (error) {
    downloadError.value = `下载安装失败: ${String(error)}`;
  } finally {
    stopInstallerProgress?.();
    stopInstallerProgress = undefined;
    downloadingRime.value = false;
  }
}
</script>

<template>
  <div class="overview">
    <section v-if="!studio.env && !studio.scanError" class="loading" role="status">
      <strong>正在扫描 Rime 环境…</strong>
      <el-skeleton animated :rows="5" />
    </section>
    <section v-else-if="studio.scanError" class="setup panel" role="alert">
      <el-icon :size="34"><Warning /></el-icon>
      <h2>无法读取 Rime 环境</h2>
      <p>{{ studio.scanError }}</p>
      <div class="row">
        <el-button
          type="primary"
          :icon="Refresh"
          :disabled="studio.mutationBusy"
          @click="studio.loadEnvironment"
          >重新扫描</el-button
        >
        <EnvironmentDiagnostics />
      </div>
    </section>
    <section v-else-if="!studio.hasDeployer" class="setup panel">
      <div class="glyph" aria-hidden="true">中</div>
      <h2>未找到小狼毫部署工具</h2>
      <p>首次使用请先安装小狼毫。已经安装的用户可以指定 WeaselDeployer.exe 的位置。</p>
      <div class="row">
        <el-button
          type="primary"
          :icon="Download"
          :loading="downloadingRime"
          @click="autoDownloadAndInstall"
          >下载安装小狼毫</el-button
        >
        <el-button :disabled="downloadingRime" @click="specifyDeployer">已安装，指定路径</el-button>
        <el-button text @click="openDownloadPage">官网手动下载</el-button>
      </div>
      <div v-if="downloadingRime" role="status" class="download-status">
        {{ downloadStatus }}
        <el-progress
          v-if="downloadPercent !== undefined"
          :percentage="Math.round(downloadPercent)"
        />
      </div>
      <el-alert
        v-if="downloadError"
        :title="downloadError"
        type="error"
        show-icon
        :closable="false"
      />
      <div class="row">
        <el-button
          :loading="studio.scanning"
          :disabled="studio.mutationBusy"
          size="small"
          :icon="Refresh"
          @click="studio.loadEnvironment"
          >重新扫描</el-button
        >
        <EnvironmentDiagnostics />
      </div>
    </section>
    <template v-else>
      <header class="summary row">
        <div class="glyph" aria-hidden="true">中</div>
        <div class="schema-heading">
          <el-dropdown
            trigger="click"
            :disabled="locked || !schemas.length"
            max-height="360"
            @command="chooseSchema"
          >
            <button
              type="button"
              class="schema-trigger"
              aria-label="切换输入方案"
              :disabled="locked || !schemas.length"
            >
              <span>{{
                schema?.name ||
                form.schema_id ||
                studio.env?.active_schema ||
                (loading ? "正在读取方案…" : "选择输入方案")
              }}</span>
              <el-icon :size="15"><ArrowDown /></el-icon>
            </button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item
                  v-for="item in schemas"
                  :key="item.id"
                  :command="item.id"
                  :disabled="item.id === form.schema_id"
                >
                  {{ item.name }} · {{ item.id }} {{ item.id === form.schema_id ? "（当前）" : "" }}
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
          <div class="schema-meta">
            <span v-if="form.schema_id" :title="form.schema_id">{{ form.schema_id }}</span>
            <button
              type="button"
              :title="'调整候选窗主题 · ' + theme"
              @click="emit('navigate', 'appearance')"
            >
              <el-icon><Brush /></el-icon><span>{{ theme }}</span>
            </button>
          </div>
        </div>
        <div class="summary-actions row">
          <EnvironmentDiagnostics />
          <el-button
            :icon="FolderAdd"
            size="small"
            :loading="studio.backingUp"
            :disabled="studio.mutationBusy"
            @click="studio.createManualBackup"
            >创建备份</el-button
          >
        </div>
      </header>

      <div v-if="!ready && loading" class="loading" role="status">
        <el-skeleton :rows="5" animated />
      </div>
      <div v-else-if="!ready" class="panel settings-error" role="alert">
        <strong>无法读取当前配置</strong>
        <p>{{ error }}</p>
        <div class="row">
          <el-button size="small" @click="loadSettings">重新读取</el-button>
          <el-button size="small" @click="emit('navigate', 'editor')">打开配置中心</el-button>
        </div>
      </div>
      <template v-else>
        <section class="panel workspace-panel">
          <div class="preview">
            <header class="row">
              <h2>候选窗预览</h2>
              <span class="hint">使用示例词条</span>
            </header>
            <div class="samples row">
              <el-input
                v-model="sample"
                :prefix-icon="Search"
                maxlength="48"
                placeholder="输入拼音，如 nihao"
                clearable
                aria-label="输入拼音预览候选词"
              />
              <button
                v-for="word in ['nihao', 'rime', 'wusong']"
                :key="word"
                type="button"
                :aria-pressed="sample === word"
                @click="sample = word"
              >
                {{ word }}
              </button>
            </div>
            <div class="preview-surface">
              <div class="candidate-window">
                <div v-if="!form.inline_preedit" class="preedit">{{ sample || "wo'men" }}</div>
                <div class="candidates" :class="{ vertical: !form.horizontal }">
                  <span v-for="(word, index) in candidates" :key="index" class="candidate"
                    ><small>{{ index + 1 }}</small
                    >{{ word }}</span
                  >
                </div>
              </div>
            </div>
          </div>
          <div class="controls">
            <header class="row">
              <h2>候选设置</h2>
              <button type="button" class="text-link" @click="emit('navigate', 'quick')">
                全部设置 <el-icon><ArrowRight /></el-icon>
              </button>
            </header>
            <div class="row">
              <span>每页词数</span>
              <el-segmented
                v-model="form.page_size"
                aria-label="每页候选词数"
                :options="sizes"
                :disabled="locked || !form.schema_id"
                @change="autoSave"
              />
            </div>
            <div class="row">
              <span>排列方向</span>
              <el-segmented
                v-model="form.horizontal"
                aria-label="排列方向"
                :disabled="locked || !form.schema_id"
                :options="[
                  { label: '横排', value: true },
                  { label: '竖排', value: false },
                ]"
                @change="autoSave"
              />
            </div>
            <div class="row">
              <span>拼音位置</span>
              <el-segmented
                v-model="form.inline_preedit"
                aria-label="拼音位置"
                :disabled="locked || !form.schema_id"
                :options="[
                  { label: '光标处', value: true },
                  { label: '候选窗', value: false },
                ]"
                @change="autoSave"
              />
            </div>
            <span class="hint" role="status">{{
              !form.schema_id
                ? "请先选择输入方案"
                : saving
                  ? "正在保存…"
                  : "本页修改自动保存，部署后生效"
            }}</span>
          </div>
        </section>

        <section v-if="hasRimeIce" class="panel ice">
          <header class="row">
            <h2>雾凇拼音</h2>
            <span class="hint">常用开关</span>
            <button type="button" class="text-link" @click="emit('navigate', 'quick')">
              <el-icon><Setting /></el-icon> 详细设置
            </button>
          </header>
          <div class="switch-grid">
            <div v-for="item in switches" :key="item.key" class="row switch">
              <span>{{ item.label }}</span>
              <el-switch
                v-model="iceSettings[item.key]"
                :aria-label="item.label"
                :disabled="locked"
                @change="autoSave"
              />
            </div>
          </div>
        </section>
        <div v-else class="panel ice row">
          <div>
            <h2>尚未检测到雾凇拼音</h2>
            <span class="hint">可继续使用当前方案，或在方案管理中安装雾凇拼音。</span>
          </div>
          <el-button size="small" @click="emit('navigate', 'schemas')">方案管理</el-button>
        </div>
      </template>
    </template>

    <section
      v-if="studio.env && !studio.scanError"
      class="data-strip panel"
      aria-label="配置与数据"
    >
      <button type="button" class="row" @click="inspect('files')">
        <el-icon><Files /></el-icon>
        配置文件 <strong>{{ foundFiles }}/{{ studio.env.custom_files.length }}</strong>
        <el-icon class="arrow"><ArrowRight /></el-icon>
      </button>
      <div class="row sync">
        <button type="button" class="row" @click="inspect('userdb')">
          <el-icon><Collection /></el-icon>
          用户词库 <strong>{{ studio.env.user_dicts.length }}</strong>
          <el-icon class="arrow"><ArrowRight /></el-icon>
        </button>
        <el-button
          size="small"
          :icon="Refresh"
          :disabled="studio.mutationBusy || !studio.hasDeployer"
          :loading="studio.syncing"
          @click="studio.syncUserdb"
          >立即同步</el-button
        >
      </div>
      <button type="button" class="row" @click="inspect('backups')">
        <el-icon><Clock /></el-icon>
        配置备份 <strong>{{ studio.backupError ? "读取失败" : studio.backups.length }}</strong>
        <el-icon class="arrow"><ArrowRight /></el-icon>
      </button>
    </section>
    <OverviewDetails v-if="detailsMounted" v-model="showDetails" v-model:tab="tab" />
  </div>
</template>
<style scoped>
.overview {
  --panel-padding: clamp(16px, 1.75vw, 24px);
  display: grid;
  gap: 16px;
  align-content: start;
  grid-template-columns: minmax(0, 1fr);
  max-width: 1160px;
  color: var(--ink-800);
}
.row {
  display: flex;
  align-items: center;
  gap: 10px;
}
.row .el-button + .el-button {
  margin-left: 0;
}
h2 {
  margin: 0;
  font-size: 15px;
  line-height: 1.45;
  font-weight: 650;
  color: var(--ink-900);
}
.hint {
  color: var(--ink-500);
  font-size: 12px;
}
.loading,
.setup,
.settings-error {
  padding: 24px;
}
.loading {
  display: grid;
  gap: 22px;
}
.setup {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 20px;
  padding-block: clamp(36px, 8vh, 76px);
  text-align: center;
}
.setup h2 {
  font-size: 22px;
}
.setup p,
.download-status {
  max-width: 460px;
  margin: 0;
  color: var(--ink-600);
  overflow-wrap: anywhere;
}
.download-status {
  width: 100%;
}
.settings-error {
  overflow-wrap: anywhere;
}
.summary {
  gap: 14px;
  padding: 5px 2px 3px;
}
.glyph {
  display: grid;
  place-items: center;
  flex: none;
  width: 50px;
  height: 50px;
  color: var(--accent-readable);
  background: var(--color-accent-soft);
  border: 1px solid var(--brand-200);
  border-radius: 14px;
  font:
    700 29px/1 "STKaiti",
    "KaiTi",
    serif;
}
.schema-heading {
  min-width: 0;
  display: grid;
  gap: 4px;
}
.schema-heading :deep(.el-dropdown) {
  min-width: 0;
}
.schema-trigger,
.schema-meta button,
.text-link,
.data-strip button:not(.el-button) {
  padding: 0;
  border: 0;
  background: transparent;
  display: inline-flex;
  gap: 7px;
  min-width: 0;
  align-items: center;
  color: inherit;
}
.schema-trigger {
  font-size: 22px;
  color: var(--ink-900);
  font-weight: 680;
  line-height: 1.3;
}
.schema-trigger span,
.schema-meta span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.schema-meta {
  display: flex;
  align-items: center;
  font-size: 12px;
  color: var(--ink-500);
}
.schema-meta > span {
  font: 12px var(--font-mono);
}
.schema-meta button {
  gap: 5px;
  line-height: 1.2;
}
.schema-meta > span + button {
  margin-left: 12px;
  padding-left: 12px;
  border-left: 1px solid var(--color-line);
}
.summary-actions {
  margin-left: auto;
  flex: none;
}
.summary-actions :deep(.el-button) {
  padding: 0 12px;
  height: 32px;
  font-size: 13px;
}
.text-link {
  margin-left: auto;
  gap: 4px;
  font-size: 13px;
  color: var(--accent-readable);
  font-weight: 550;
}
.schema-trigger:enabled:hover,
.schema-meta button:hover,
.text-link:hover,
.data-strip button:not(.el-button):hover {
  color: var(--accent-readable);
  text-decoration: underline;
  text-underline-offset: 4px;
}
.workspace-panel {
  display: grid;
  grid-template-columns: minmax(0, 1.65fr) minmax(304px, 1fr);
}
.preview,
.controls {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: var(--panel-padding);
}
.samples {
  gap: 7px;
}
.samples .el-input {
  min-width: 0;
}
.samples button {
  border: 1px solid var(--color-line-soft);
  border-radius: 6px;
  background: var(--color-surface-soft);
  color: var(--ink-600);
  padding: 5px 9px;
  font: 12px/17px var(--font-mono);
}
.samples button:hover,
.samples button[aria-pressed="true"] {
  background: var(--color-accent-soft);
  border-color: var(--brand-300);
  color: var(--ink-900);
}
.preview-surface {
  display: grid;
  place-items: center;
  flex: 1;
  min-height: 112px;
  padding: 14px 10px;
  border-radius: var(--radius-sm);
  background:
    radial-gradient(
        circle,
        color-mix(in srgb, var(--ink-500) 14%, transparent) 0.9px,
        transparent 1.1px
      )
      center / 15px 15px,
    var(--color-surface-soft);
}
.candidate-window {
  max-width: 100%;
  padding: 8px;
  border-radius: 10px;
  background: var(--color-surface);
  box-shadow: var(--shadow-md);
  border: 1px solid var(--color-line);
  overflow-wrap: anywhere;
}
.preedit {
  font: 13px/1.5 var(--font-mono);
  padding: 0 5px 4px;
}
.candidates {
  display: flex;
  align-items: flex-start;
  gap: 3px;
  flex-wrap: wrap;
}
.vertical {
  flex-direction: column;
}
.candidate {
  display: inline-flex;
  align-items: baseline;
  gap: 4px;
  padding: 3px 6px;
  border-radius: 5px;
  font-size: 14px;
  color: var(--ink-900);
}
.candidate:first-child {
  background: var(--color-accent);
  color: var(--workbench-button-text, white);
}
.candidate small {
  font-size: 11px;
}
.candidate:not(:first-child) small {
  color: var(--ink-500);
}
.controls {
  border-left: 1px solid var(--color-line-soft);
  justify-content: space-between;
  font-size: 13px;
}
.controls .row {
  justify-content: space-between;
}
.controls .el-segmented {
  width: 64%;
  font-size: 13px;
}
.ice {
  padding: 16px var(--panel-padding);
}
.ice.row {
  justify-content: space-between;
}
.switch-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  column-gap: clamp(24px, 3vw, 48px);
  margin-top: 10px;
}
.switch {
  justify-content: space-between;
  font-size: 13px;
  padding-block: 5px;
}
.switch:nth-child(n + 4) {
  border-top: 1px solid var(--color-line-soft);
}
.data-strip {
  display: grid;
  grid-template-columns: 1fr 1.4fr 1fr;
  padding-block: 12px;
}
.data-strip > * {
  justify-content: center;
}
.data-strip > * + * {
  border-left: 1px solid var(--color-line-soft) !important;
}
.data-strip button:not(.el-button) {
  color: var(--ink-600);
  font-size: 13px;
  min-height: 36px;
}
.data-strip strong {
  color: var(--ink-900);
  font-size: 15px;
}
.data-strip .el-icon {
  font-size: 17px;
}
.data-strip .arrow {
  font-size: 12px;
}
.sync {
  gap: 16px;
}
@media (max-height: 710px) {
  .overview {
    --panel-padding: 14px;
    gap: 10px;
  }
  .summary {
    padding-block: 0;
  }
  .preview,
  .controls {
    gap: 9px;
  }
  .preview-surface {
    min-height: 94px;
  }
  .ice {
    padding-block: 12px;
  }
  .switch-grid {
    margin-top: 5px;
  }
  .switch {
    padding-block: 2px;
  }
  .data-strip {
    padding-block: 7px;
  }
}
</style>
