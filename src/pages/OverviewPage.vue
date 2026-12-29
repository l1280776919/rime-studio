<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowDown,
  ArrowRight,
  Download,
  FolderAdd,
  Refresh,
  Warning,
  CircleCheck,
  ChatDotRound,
  Switch,
  ScaleToOriginal,
  Connection,
  EditPen,
  Search,
} from "@element-plus/icons-vue";
import { api } from "../api";
import { presets } from "../appearance/schemes";
import EnvironmentDiagnostics from "../components/common/EnvironmentDiagnostics.vue";
import { confirmSchemaDeployment } from "../composables/confirmSchemaDeployment";
import { useConfigReload } from "../composables/useConfigReload";
import { useQuickSettings } from "../composables/useQuickSettings";
import { useStudioStore } from "../stores/studio";
import { formatBytes } from "../utils";
import { rimeToCssColor } from "../utils/rimeColor";
import { formatInvokeError } from "../utils/error";
import CandidatePreview from "../components/common/CandidatePreview.vue";
import OverviewData from "../components/overview/OverviewData.vue";
import MistLandscape from "../components/common/MistLandscape.vue";

const emit = defineEmits<{
  saved: [];
  deploy: [];
  navigate: [key: string];
  navigateSetting: [id: string];
}>();
const studio = useStudioStore();
const { form, iceSettings, schemas, hasRimeIce, document, error, previewAppearance } =
  useQuickSettings(() => studio.env);
const { ready, saving, loading } = document;
const schema = computed(() => schemas.value.find((item) => item.id === form.schema_id));
const theme = computed(() => {
  const view = previewAppearance.value;
  const name = view.theme_name || studio.env?.theme_name;
  return (
    presets.find((item) => item.name === name)?.label ||
    view.custom_schemes?.find((item) => item.name === name)?.label ||
    name ||
    "系统默认"
  );
});
const locked = computed(
  () => !ready.value || loading.value || studio.mutationBusy || saving.value || !!studio.scanError,
);
const sizes = computed(() => [...new Set([5, 7, 9, 10, form.page_size])].sort((a, b) => a - b));
const switches = [
  { key: "emoji", label: "Emoji 表情联想", icon: ChatDotRound },
  { key: "traditionalization", label: "简繁转换", icon: Switch },
  { key: "ascii_punct", label: "英文半角标点", icon: EditPen },
  { key: "full_shape", label: "全角字符", icon: ScaleToOriginal },
  { key: "fuzzy_pinyin", label: "模糊音", icon: Connection },
  { key: "search_single_char", label: "辅码单字优先", icon: Search },
] as const;

function loadSettings() {
  if (studio.hasDeployer) void document.load();
}
onMounted(loadSettings);
useConfigReload(() => studio.env, loadSettings);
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
      <div class="setup-scene">
        <MistLandscape />
        <div class="glyph" aria-hidden="true">中</div>
      </div>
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
              <i
                class="scheme-swatch"
                aria-hidden="true"
                :style="{
                  background: rimeToCssColor(previewAppearance.back_color, '#fff'),
                  '--highlight': rimeToCssColor(
                    previewAppearance.hilited_candidate_back_color,
                    '#2563eb',
                  ),
                }"
              /><span>{{ theme }}</span>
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
        <div class="overview-grid">
          <section class="panel preview-panel" :class="{ vertical: !form.horizontal }">
            <header class="section-header row">
              <h2>候选窗预览</h2>
              <span class="hint">示例词条</span>
              <button type="button" class="text-link" @click="emit('navigate', 'appearance')">
                尺寸与配色
              </button>
              <button type="button" class="text-link" @click="emit('navigateSetting', 'page_size')">
                候选设置 <el-icon><ArrowRight /></el-icon>
              </button>
            </header>
            <CandidatePreview
              :appearance="previewAppearance"
              :emoji="hasRimeIce && iceSettings.emoji"
            />
            <div class="controls">
              <div class="setting">
                <span>每页词数</span>
                <el-segmented
                  v-model="form.page_size"
                  aria-label="每页候选词数"
                  :options="sizes"
                  :disabled="locked || !form.schema_id"
                  @change="autoSave"
                />
              </div>
              <div class="setting">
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
              <div class="setting">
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
            </div>
          </section>

          <section class="panel ice">
            <header class="section-header row">
              <h2>雾凇拼音</h2>
              <button
                v-if="hasRimeIce"
                type="button"
                class="text-link"
                @click="emit('navigateSetting', 'emoji')"
              >
                详细设置 <el-icon><ArrowRight /></el-icon>
              </button>
            </header>
            <div v-if="hasRimeIce" class="switch-list">
              <div v-for="item in switches" :key="item.key" class="row switch">
                <el-icon aria-hidden="true"><component :is="item.icon" /></el-icon>
                <span>{{ item.label }}</span>
                <el-switch
                  v-model="iceSettings[item.key]"
                  :aria-label="item.label"
                  :disabled="locked"
                  @change="autoSave"
                />
              </div>
            </div>
            <div v-else class="ice-install">
              <h3>未检测到雾凇拼音</h3>
              <p>可继续使用当前方案，也可以在方案管理中安装雾凇拼音。</p>
              <el-button @click="emit('navigate', 'schemas')">方案管理</el-button>
            </div>
          </section>
        </div>
        <div class="auto-note row" role="status">
          <el-icon v-if="form.schema_id && !saving"><CircleCheck /></el-icon>
          {{
            !form.schema_id
              ? "请先选择输入方案"
              : saving
                ? "正在保存…"
                : "本页设置自动保存，部署后生效"
          }}
          <button type="button" class="text-link" @click="emit('navigate', 'quick')">
            全部设置 <el-icon><ArrowRight /></el-icon>
          </button>
        </div>
      </template>
    </template>
    <OverviewData v-if="studio.env && !studio.scanError" />
  </div>
</template>

<style scoped>
.overview {
  --inner: clamp(15px, 1.7vw, 24px);
  display: grid;
  gap: 16px;
  align-content: start;
  grid-template-columns: minmax(0, 1fr);
  max-width: 1180px;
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
h2,
h3 {
  margin: 0;
  font-size: 15px;
  line-height: 1.45;
  font-weight: 650;
  color: var(--ink-900);
}
.hint,
.auto-note {
  font-size: 12px;
  color: var(--ink-500);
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
  gap: 18px;
  padding-block: clamp(30px, 5vh, 60px);
  overflow: hidden;
  text-align: center;
}
.setup-scene {
  position: relative;
  display: grid;
  place-items: center;
  width: calc(100% + 48px);
  height: clamp(118px, 20vh, 200px);
  margin-top: clamp(-60px, -5vh, -30px);
}
.setup h2 {
  font-size: 22px;
}
.setup p,
.download-status {
  max-width: 500px;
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
  gap: 15px;
  padding: 6px 1px;
}
.glyph {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  width: 52px;
  height: 52px;
  color: var(--accent-readable);
  border-radius: 11px;
  border: 1px solid var(--brand-200);
  background: var(--color-accent-soft);
  font:
    600 32px/1 "STKaiti",
    "KaiTi",
    serif;
  isolation: isolate;
}
.glyph::before,
.glyph::after {
  content: "";
  position: absolute;
  z-index: -1;
  opacity: 0.32;
}
.glyph::before {
  inset: 50% 0 auto;
  border-top: 1px dashed var(--accent-readable);
}
.glyph::after {
  inset: 0 auto 0 50%;
  border-left: 1px dashed var(--accent-readable);
}
.schema-heading {
  min-width: 0;
  display: grid;
  gap: 5px;
}
.schema-heading :deep(.el-dropdown) {
  min-width: 0;
}
.schema-trigger,
.schema-meta button,
.text-link {
  padding: 0;
  border: 0;
  background: transparent;
  display: inline-flex;
  gap: 7px;
  min-width: 0;
  align-items: center;
  color: inherit;
  line-height: 1.35;
}
.schema-trigger {
  font-size: 23px;
  color: var(--ink-900);
  font-weight: 680;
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
.schema-meta > span + button {
  margin-left: 12px;
  padding-left: 12px;
  border-left: 1px solid var(--color-line);
}
.scheme-swatch {
  width: 16px;
  height: 13px;
  flex: none;
  border-radius: 4px;
  box-shadow:
    inset 7px 0 var(--highlight),
    0 0 0 1px var(--color-line);
}
.summary-actions {
  margin-left: auto;
  flex: none;
}
.summary-actions :deep(.el-button) {
  height: 32px;
  font-size: 13px;
  padding-inline: 12px;
}
.text-link {
  margin-left: auto;
  gap: 4px;
  font-size: 13px;
  color: var(--accent-readable);
  font-weight: 500;
}
.text-link .el-icon {
  font-size: 12px;
}
.text-link + .text-link {
  margin-left: 6px;
  padding-left: 14px;
  border-left: 1px solid var(--color-line);
}
.schema-trigger:enabled:hover,
.schema-meta button:hover,
.text-link:hover {
  color: var(--accent-readable);
  text-decoration: underline;
  text-underline-offset: 4px;
}
.overview-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.78fr) minmax(268px, 1fr);
  gap: 16px;
}
.section-header {
  min-height: 51px;
  padding-inline: var(--inner);
  border-bottom: 1px solid var(--color-line-soft);
}
.preview-panel,
.ice {
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.sample-preview {
  flex: 1;
  --preview-height: clamp(168px, 24.5vh, 268px);
}
.vertical .sample-preview {
  --preview-height: clamp(244px, 33vh, 338px);
}
.controls {
  display: grid;
  grid-template-columns: 1.24fr 1fr 1.09fr;
  gap: clamp(10px, 1.35vw, 22px);
  margin-inline: var(--inner);
  padding: 14px 0 18px;
  border-top: 1px solid var(--color-line-soft);
  font-size: 13px;
}
.setting {
  display: grid;
  gap: 8px;
  min-width: 0;
}
.setting .el-segmented {
  width: 100%;
  min-width: 0;
  font-size: 13px;
}
.setting :deep(.el-segmented__item) {
  padding-inline: 4px;
}
.switch-list {
  flex: 1;
  display: grid;
  grid-template-rows: repeat(6, 1fr);
  padding: 0 var(--inner) 4px;
}
.switch {
  gap: 12px;
  font-size: 14px;
  min-height: 41px;
}
.switch + .switch {
  border-top: 1px solid var(--color-line-soft);
}
.switch .el-icon {
  font-size: 17px;
  color: var(--ink-500);
}
.switch .el-switch {
  margin-left: auto;
}
.ice-install {
  padding: var(--inner);
  margin: auto;
  text-align: center;
}
.ice-install p {
  line-height: 1.8;
  color: var(--ink-500);
  font-size: 13px;
}
.auto-note {
  padding-inline: 2px;
  gap: 6px;
  margin-block: -4px;
}
.auto-note > .el-icon {
  font-size: 15px;
}
@media (max-height: 712px) {
  .overview {
    gap: 11px;
  }
  .summary {
    padding-block: 0;
  }
  .glyph {
    width: 46px;
    height: 46px;
  }
  .schema-trigger {
    font-size: 21px;
  }
  .section-header {
    min-height: 43px;
  }
  .sample-preview {
    --preview-height: 140px;
  }
  .controls {
    padding: 9px 0 12px;
  }
  .setting {
    gap: 5px;
  }
  .switch {
    min-height: 38px;
  }
}
</style>
