<script setup lang="ts">
import {
  computed,
  nextTick,
  onActivated,
  onDeactivated,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  watch,
} from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { useRoute, useRouter } from "vue-router";
import { useThemePreview } from "../composables/useThemePreview";
import {
  Brush,
  Check,
  CopyDocument,
  Delete,
  Download,
  MagicStick,
  Monitor,
  Moon,
  Operation,
  Picture,
  Search,
  Sunny,
  View,
} from "@element-plus/icons-vue";
import type { AppearanceConfig, ColorScheme, ConfigPreview, RimeEnvironment } from "../types";
import { useStudioStore } from "../stores/studio";
import { api } from "../api";
import SettingsSaveBar from "../components/common/SettingsSaveBar.vue";
import SettingsPage from "../components/common/SettingsPage.vue";
import { useSaveShortcut } from "../composables/useSaveShortcut";
import { usePageDraft } from "../composables/usePageDraft";
import { mergeSettingEdits, useSettingsDocument } from "../composables/useSettingsDocument";
import { useConfigReload } from "../composables/useConfigReload";
import { useErrorHandler } from "../composables/useErrorHandler";
import TypingSandbox from "../components/common/TypingSandbox.vue";
import CandidateText from "../components/common/CandidateText.vue";
import { previewCandidates } from "../utils/typingPreview";
import { colorFields, presets } from "../appearance/schemes";
import { availableThemeName, parseThemeJson } from "../appearance/themeTransfer";
import { cssFontFamily, cssToRimeColor, rimeToCssColor } from "../utils/rimeColor";

const props = defineProps<{
  env?: RimeEnvironment;
}>();

const emit = defineEmits<{
  saved: [];
  deploy: [];
}>();

const studio = useStudioStore();
let programmaticChange = false;

const { withErrorHandling, error } = useErrorHandler();

// Backdrop mode for preview stage
const backdropMode = ref<"light" | "dark" | "mesh">("light");
const tabs = [
  { key: "schemes", label: "配色方案", icon: Brush },
  { key: "geometry", label: "字体与布局", icon: Operation },
  { key: "colors", label: "颜色微调", icon: MagicStick },
  { key: "info", label: "保存范围", icon: View },
] as const;
const activeSettingTab = ref<(typeof tabs)[number]["key"]>("schemes");
const schemeQuery = ref("");

// Track custom schemes created by copying presets
type ColorKey = (typeof colorFields)[number]["key"];
type SchemeColors = Record<ColorKey, string>;
interface CustomScheme {
  name: string;
  label: string;
  colors: SchemeColors;
}
const CUSTOM_SCHEMES_STORAGE_KEY = "rime-studio:custom-schemes:v1";
const customSchemes = ref<CustomScheme[]>([]);
const systemFonts = ref<string[]>();
const loadingFonts = ref(false);
const fontsUnavailable = ref(false);
const showPreviewDialog = ref(false);
const configPreview = ref<ConfigPreview>();
const previewing = ref(false);

// Merge presets + custom schemes for display
const allSchemes = computed(() => [
  ...presets.map((p) => ({
    ...p,
    isSystem: true as const,
    isActive: form.theme_name === p.name,
  })),
  ...customSchemes.value.map((c) => ({
    name: c.name,
    label: c.label,
    colors: c.colors,
    isSystem: false as const,
    isActive: form.theme_name === c.name,
  })),
]);

const activeScheme = computed(() => allSchemes.value.find((scheme) => scheme.isActive));
const visibleSchemes = computed(() => {
  const term = schemeQuery.value.trim().toLowerCase();
  return allSchemes.value.filter(({ name, label, isSystem }) =>
    `${name} ${label} ${isSystem ? "预设" : "自定义"}`.toLowerCase().includes(term),
  );
});

function markEdited() {
  if (programmaticChange) return;

  const currentScheme = customSchemes.value.find((scheme) => scheme.name === form.theme_name);
  if (currentScheme) {
    currentScheme.colors = colorsFromConfig(form);
    persistCustomSchemes();
  }
}

const form = reactive<AppearanceConfig>({
  theme_name: "rime_studio_blue",
  font_point: 11,
  label_font_point: 10,
  font_face: "",
  label_font_face: "",
  page_size: 7,
  switch_key: "shift",
  horizontal: true,
  inline_preedit: true,
  candidate_format: "%c. %@",
  corner_radius: 8,
  border_height: 4,
  border_width: 4,
  line_spacing: 6,
  spacing: 8,
  back_color: "0xFFF6F0",
  border_color: "0xF5E0CD",
  text_color: "0x6E4D33",
  candidate_text_color: "0x6E4D33",
  comment_text_color: "0xAE937A",
  hilited_text_color: "0xFFFFFF",
  hilited_back_color: "0xD48E3B",
  hilited_candidate_text_color: "0xFFFFFF",
  hilited_candidate_back_color: "0xD48E3B",
});

function colorsFromConfig(config: { [K in ColorKey]: string }): SchemeColors {
  return Object.fromEntries(colorFields.map(({ key }) => [key, config[key]])) as SchemeColors;
}

function isStoredCustomScheme(value: unknown): value is CustomScheme {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<CustomScheme>;
  return (
    typeof candidate.name === "string" &&
    candidate.name.length > 0 &&
    typeof candidate.label === "string" &&
    Boolean(candidate.colors) &&
    colorFields.every(({ key }) => typeof candidate.colors?.[key] === "string")
  );
}

function loadCustomSchemes() {
  try {
    const stored = window.localStorage.getItem(CUSTOM_SCHEMES_STORAGE_KEY);
    if (!stored) return;

    const parsed: unknown = JSON.parse(stored);
    if (Array.isArray(parsed)) {
      customSchemes.value = parsed.filter(isStoredCustomScheme);
    }
  } catch {
    try {
      window.localStorage.removeItem(CUSTOM_SCHEMES_STORAGE_KEY);
    } catch {
      /* Storage can be unavailable. */
    }
  }
}

function persistCustomSchemes() {
  try {
    window.localStorage.setItem(CUSTOM_SCHEMES_STORAGE_KEY, JSON.stringify(customSchemes.value));
  } catch {
    ElMessage.warning("主题草稿缓存不可用，配置文件的保存仍可继续");
  }
}

function colorSchemeFromCustom(scheme: CustomScheme): ColorScheme {
  return {
    name: scheme.name,
    label: scheme.label,
    ...scheme.colors,
  };
}

function customFromColorScheme(scheme: ColorScheme): CustomScheme {
  return {
    name: scheme.name,
    label: scheme.label,
    colors: colorsFromConfig(scheme),
  };
}

function payloadFromForm(): AppearanceConfig {
  return {
    ...form,
    custom_schemes: customSchemes.value.map(colorSchemeFromCustom),
  };
}

function normalizeAppearance(config: AppearanceConfig): AppearanceConfig {
  const schemes = [...(config.custom_schemes ?? [])];
  if (!presets.some((preset) => preset.name === config.theme_name)) {
    const index = schemes.findIndex((scheme) => scheme.name === config.theme_name);
    const current = {
      name: config.theme_name,
      label: schemes[index]?.label ?? config.theme_name,
      ...colorsFromConfig(config),
    };
    if (index < 0) schemes.push(current);
    else schemes[index] = current;
  }
  return { ...config, custom_schemes: schemes };
}

const previewStyle = computed(() => ({
  backgroundColor: rimeToCssColor(form.back_color),
  borderColor: rimeToCssColor(form.border_color),
  borderRadius: `${form.corner_radius}px`,
  borderWidth: `${form.border_width}px`,
  borderStyle: "solid",
  padding: `${form.border_height + 4}px ${form.border_width + 4}px`,
}));
const previewPreeditStyle = computed(() => ({
  paddingBottom: `${form.line_spacing}px`,
  marginBottom: `${form.line_spacing}px`,
}));
const previewFontFamily = computed(() => cssFontFamily(form.font_face));
const previewWords = computed(() =>
  previewCandidates("women").slice(0, Math.max(1, form.page_size || 7)),
);
const previewCandidateStyle = computed(() => ({
  color: rimeToCssColor(form.candidate_text_color),
  fontSize: `${form.font_point}pt`,
  fontFamily: previewFontFamily.value,
}));
const previewHighlightStyle = computed(() => ({
  ...previewCandidateStyle.value,
  backgroundColor: rimeToCssColor(form.hilited_candidate_back_color),
  color: rimeToCssColor(form.hilited_candidate_text_color),
  borderRadius: `${Math.max(0, form.corner_radius - 2)}px`,
  padding: "2px 6px",
}));

function setColor(key: (typeof colorFields)[number]["key"], value: string | null) {
  if (!value) return;
  form[key] = cssToRimeColor(value);
}

function applyConfig(config: AppearanceConfig) {
  programmaticChange = true;
  Object.assign(form, config);
  nextTick(() => {
    programmaticChange = false;
  });
}

function applyPreset(preset: (typeof presets)[number]) {
  programmaticChange = true;
  form.theme_name = preset.name;
  Object.assign(form, preset.colors);
  ElMessage.info(`已预览「${preset.label}」，保存并部署后生效`);
  nextTick(() => {
    programmaticChange = false;
  });
}

function copyScheme(preset: CustomScheme) {
  const base = preset.name.startsWith("rime_studio_") ? preset.name : "rime_studio_" + preset.name;
  const newId = availableThemeName(
    `${base}_copy`,
    allSchemes.value.map((scheme) => scheme.name),
  );

  const label = availableThemeName(
    `${preset.label} · 副本`,
    allSchemes.value.map((item) => item.label),
  );
  customSchemes.value.push({ name: newId, label, colors: { ...preset.colors } });
  persistCustomSchemes();

  programmaticChange = true;
  form.theme_name = newId;
  schemeQuery.value = "";
  Object.assign(form, preset.colors);
  ElMessage.success(`已复制为自定义方案，可自由调整配色`);
  nextTick(() => {
    programmaticChange = false;
  });
}

function selectScheme(scheme: { name: string; colors: SchemeColors; isSystem?: boolean }) {
  if (scheme.isSystem) {
    const preset = presets.find((p) => p.name === scheme.name);
    if (preset) {
      applyPreset(preset);
      return;
    }
  }
  programmaticChange = true;
  form.theme_name = scheme.name;
  Object.assign(form, scheme.colors);
  nextTick(() => {
    programmaticChange = false;
  });
}

async function deleteCustomScheme(scheme: CustomScheme) {
  if (studio.mutationBusy || !scheme.name.startsWith("rime_studio_")) return;
  try {
    await ElMessageBox.confirm(
      `移除「${scheme.label}」？保存后才会修改配置文件。`,
      "移除自定义配色",
      { type: "warning", confirmButtonText: "移除", cancelButtonText: "取消" },
    );
  } catch {
    return;
  }
  customSchemes.value = customSchemes.value.filter((c) => c.name !== scheme.name);
  persistCustomSchemes();
  if (form.theme_name === scheme.name) {
    applyPreset(presets[0]);
  }
  ElMessage.success(`已移除「${scheme.label}」，保存后生效`);
}

const isLocked = computed(() => activeScheme.value?.isSystem ?? true);
// Edit the user-facing name without changing the YAML key that selects this scheme.
const schemeLabel = computed({
  get: () => activeScheme.value?.label ?? form.theme_name,
  set(label: string) {
    const current = customSchemes.value.find((item) => item.name === form.theme_name);
    if (current) current.label = label;
  },
});

async function prepareAppearance(draft: AppearanceConfig): Promise<AppearanceConfig> {
  if (draft.custom_schemes?.some((item) => !item.label.trim())) {
    throw new Error("请在「字体与布局」中填写自定义主题名称。");
  }
  const baseline = document.savedSnapshot();
  const current = normalizeAppearance(await api.getAppearance());
  return mergeSettingEdits(baseline, draft, current);
}

const document = useSettingsDocument<AppearanceConfig>(
  payloadFromForm,
  (config) => {
    customSchemes.value = (config.custom_schemes ?? []).map(customFromColorScheme);
    applyConfig(config);
    persistCustomSchemes();
  },
  () => withErrorHandling(async () => normalizeAppearance(await api.getAppearance())),
  (config) =>
    withErrorHandling(() =>
      studio.runSettingsWrite(async () =>
        normalizeAppearance(await api.saveAppearance(await prepareAppearance(config))),
      ),
    ),
);
const { loading, ready, dirty } = document;
usePageDraft("appearance", dirty);
const previewActive = ref(false);
const route = useRoute();
const router = useRouter();
useThemePreview(
  () =>
    route.name === "appearance" &&
    typeof route.query.previewTheme === "string" &&
    presets.some((item) => item.name === route.query.previewTheme)
      ? route.query.previewTheme
      : undefined,
  () => previewActive.value && ready.value && !loading.value && !document.saving.value,
  () => dirty.value,
  (name) => {
    const preset = presets.find((item) => item.name === name);
    if (preset) {
      schemeQuery.value = "";
      applyPreset(preset);
    }
  },
  async () => {
    try {
      await ElMessageBox.confirm("预览其他配色会替换当前颜色，字体和布局保持不变。", "预览配色", {
        confirmButtonText: "预览配色",
        cancelButtonText: "继续编辑",
      });
      return true;
    } catch {
      return false;
    }
  },
  async (name) => {
    if (route.name !== "appearance" || route.query.previewTheme !== name) return;
    const query = { ...route.query };
    delete query.previewTheme;
    await router.replace({ query });
  },
);
async function loadAppearance() {
  await document.load();
}
useConfigReload(() => props.env, loadAppearance);
// Reactivation starts the clean-document reload before allowing a requested preview.
onActivated(() => {
  previewActive.value = true;
});
onDeactivated(() => {
  previewActive.value = false;
});
onBeforeUnmount(document.dispose);

async function previewAppearance() {
  if (!ready.value || loading.value || document.saving.value || previewing.value) return;
  previewing.value = true;
  const preview = await withErrorHandling(async () =>
    api.previewAppearance(await prepareAppearance(payloadFromForm())),
  );
  if (preview) {
    configPreview.value = preview;
    showPreviewDialog.value = true;
  }
  previewing.value = false;
}

function diffLineClass(line: string) {
  if (line.startsWith("+ ")) return "added";
  if (line.startsWith("- ")) return "removed";
  return "";
}

async function saveAppearance(shouldDeploy = false) {
  if (studio.mutationBusy) return;
  if (ready.value && !loading.value && !document.saving.value && !dirty.value) {
    if (shouldDeploy) emit("deploy");
    return;
  }
  if (!ready.value || loading.value || document.saving.value) return;
  if (await document.save()) {
    emit("saved");
    if (dirty.value) {
      ElMessage.info("已保存提交时的主题，后续修改请再次保存");
      return;
    }
    ElMessage.success(shouldDeploy ? "外观配置已保存，开始部署" : "外观配置已保存");
    if (shouldDeploy) emit("deploy");
  }
}

const showThemeExportDialog = ref(false);
const themeExportText = ref("");
const importError = ref("");

function openThemeExport() {
  importError.value = "";
  themeExportText.value = JSON.stringify(
    {
      theme_name: form.theme_name,
      label: schemeLabel.value,
      corner_radius: form.corner_radius,
      font_point: form.font_point,
      spacing: form.spacing,
      line_spacing: form.line_spacing,
      colors: colorsFromConfig(form),
    },
    null,
    2,
  );
  showThemeExportDialog.value = true;
}

function importCustomThemeJson() {
  try {
    const { name: id, label, colors, layout } = parseThemeJson(themeExportText.value);
    const names = allSchemes.value.map((scheme) => scheme.name);
    const base = id.startsWith("rime_studio_") ? id : "rime_studio_" + (id || "import");
    const name = availableThemeName(names.includes(base) ? base + "_copy" : base, names);
    const scheme = {
      name,
      label: availableThemeName(
        label || "导入配色",
        allSchemes.value.map((item) => item.label),
      ),
      colors: { ...colorsFromConfig(form), ...colors },
    };
    customSchemes.value.push(scheme);
    schemeQuery.value = "";
    selectScheme(scheme);
    Object.assign(form, layout);
    persistCustomSchemes();
    ElMessage.success("已添加为自定义方案，保存并部署后生效");
    showThemeExportDialog.value = false;
  } catch (reason) {
    importError.value = reason instanceof Error ? reason.message : "导入失败，请检查配色内容。";
  }
}
async function copyThemeJson() {
  try {
    await navigator.clipboard.writeText(themeExportText.value);
    ElMessage.success("已复制配色 JSON");
  } catch {
    ElMessage.warning("无法访问剪贴板，请在文本框内全选并复制。");
  }
}

watch(
  () => ({ ...form }),
  () => markEdited(),
  { deep: true },
);

// Font enumeration is optional and can be slow. A failure must not mask a configuration error.
watch(activeSettingTab, async (tab) => {
  if (tab !== "geometry" || systemFonts.value || loadingFonts.value) return;
  loadingFonts.value = true;
  fontsUnavailable.value = false;
  try {
    systemFonts.value = await api.listSystemFonts();
  } catch {
    fontsUnavailable.value = true;
  } finally {
    loadingFonts.value = false;
  }
});

onMounted(() => {
  loadCustomSchemes();
  void loadAppearance();
});

async function resetChanges() {
  if (!dirty.value || loading.value || document.saving.value || studio.mutationBusy) return;
  try {
    await ElMessageBox.confirm(
      "将撤销本页尚未保存的修改，并重新读取磁盘上的主题配置。",
      "撤销修改",
      {
        confirmButtonText: "撤销修改",
        cancelButtonText: "继续编辑",
        type: "warning",
      },
    );
  } catch {
    return;
  }
  if (document.reset()) await document.load();
}

useSaveShortcut(() => saveAppearance(false));
</script>

<template>
  <SettingsPage
    class="appearance-workshop studio-page-container"
    title="主题配置"
    :ready="ready"
    :loading="loading"
    :error="error"
    @retry="loadAppearance"
  >
    <div class="studio-page-actionbar">
      <span class="actionbar-meta current-scheme" :title="form.theme_name"
        >当前主题：{{ schemeLabel || form.theme_name }}</span
      >
      <div class="studio-page-header-actions">
        <TypingSandbox :appearance="form" />
        <el-button :icon="Download" @click="openThemeExport"> 导入 / 导出 </el-button>
        <el-button :icon="View" :loading="previewing" @click="previewAppearance">
          预览变更
        </el-button>
      </div>
    </div>
    <SettingsSaveBar
      :ready="ready"
      :dirty="dirty"
      :loading="loading"
      :saving="document.saving.value"
      :deploying="studio.deploying"
      :busy="studio.mutationBusy"
      :has-deployer="studio.hasDeployer"
      @save="saveAppearance(false)"
      @deploy="saveAppearance(true)"
      @reset="resetChanges"
      @retry="loadAppearance"
    />

    <!-- Main Visual Stage: Desktop Simulation Preview -->
    <section class="theme-stage-panel panel">
      <div class="stage-backdrop-bar">
        <div class="backdrop-kicker">
          <el-icon><Monitor /></el-icon>
          <span>预览背景</span>
        </div>
        <div class="backdrop-controls">
          <button
            type="button"
            class="backdrop-pill"
            :class="{ active: backdropMode === 'light' }"
            @click="backdropMode = 'light'"
          >
            <el-icon><Sunny /></el-icon> 浅色桌面
          </button>
          <button
            type="button"
            class="backdrop-pill"
            :class="{ active: backdropMode === 'dark' }"
            @click="backdropMode = 'dark'"
          >
            <el-icon><Moon /></el-icon> 暗夜深空
          </button>
          <button
            type="button"
            class="backdrop-pill"
            :class="{ active: backdropMode === 'mesh' }"
            @click="backdropMode = 'mesh'"
          >
            <el-icon><Picture /></el-icon> 质感幻境
          </button>
        </div>
      </div>

      <!-- Live Canvas -->
      <div class="stage-canvas" :class="`canvas-backdrop-${backdropMode}`">
        <div class="stage-weasel-container">
          <!-- Inline Preedit Simulation -->
          <div
            v-if="form.inline_preedit"
            class="stage-inline-preedit"
            :style="{
              color: rimeToCssColor(form.text_color),
              fontSize: `${form.font_point}pt`,
              fontFamily: previewFontFamily,
            }"
          >
            <span class="preedit-text">wo'men</span>
            <span class="preedit-caret" />
          </div>

          <!-- Realistic Weasel Floating Box -->
          <div class="stage-candidate-box" :style="previewStyle">
            <!-- Non-inline Preedit Header -->
            <div v-if="!form.inline_preedit" class="stage-box-preedit" :style="previewPreeditStyle">
              <span
                :style="{
                  color: rimeToCssColor(form.text_color),
                  fontSize: `${form.font_point}pt`,
                }"
              >
                wo'men
              </span>
              <strong
                :style="{
                  color: rimeToCssColor(form.hilited_text_color),
                  background: rimeToCssColor(form.hilited_back_color),
                  borderRadius: '3px',
                  padding: '1px 5px',
                  fontSize: `${form.font_point}pt`,
                  marginLeft: '6px',
                }"
              >
                我们
              </strong>
            </div>

            <!-- Candidate List -->
            <div
              class="stage-candidates-list"
              :class="{ 'layout-vertical': !form.horizontal }"
              :style="{ gap: `${form.horizontal ? form.spacing : form.line_spacing}px` }"
            >
              <CandidateText
                v-for="(word, index) in previewWords"
                :key="word"
                class="candidate-item"
                :class="{ hilited: index === 0 }"
                :style="index === 0 ? previewHighlightStyle : previewCandidateStyle"
                :word="word"
                :format="form.candidate_format"
                :index="index"
                :label-size="`${form.label_font_point}pt`"
                :label-font="cssFontFamily(form.label_font_face || form.font_face)"
                :label-color="index === 0 ? undefined : rimeToCssColor(form.comment_text_color)"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- Quick Interactive Knobs bar -->
      <div class="stage-knobs-bar">
        <div class="knob-group">
          <span class="knob-label">候选方向</span>
          <el-segmented
            v-model="form.horizontal"
            size="small"
            :options="[
              { label: '横排', value: true },
              { label: '竖排', value: false },
            ]"
          />
        </div>

        <div class="knob-group">
          <span class="knob-label">光标处编码</span>
          <el-segmented
            v-model="form.inline_preedit"
            size="small"
            :options="[
              { label: '行内跟随', value: true },
              { label: '框内显示', value: false },
            ]"
          />
        </div>

        <div class="knob-divider" />

        <div class="knob-group slider-knob">
          <span class="knob-label">字号 {{ form.font_point }}pt</span>
          <el-slider
            v-model="form.font_point"
            :min="10"
            :max="32"
            size="small"
            aria-label="候选字号"
          />
        </div>

        <div class="knob-group slider-knob">
          <span class="knob-label">圆角 {{ form.corner_radius }}px</span>
          <el-slider
            v-model="form.corner_radius"
            :min="0"
            :max="24"
            size="small"
            aria-label="候选窗圆角"
          />
        </div>

        <div class="knob-group slider-knob">
          <span class="knob-label"
            >{{ form.horizontal ? "间距" : "行距" }}
            {{ form.horizontal ? form.spacing : form.line_spacing }}px</span
          >
          <el-slider
            v-if="form.horizontal"
            v-model="form.spacing"
            :min="0"
            :max="24"
            size="small"
            aria-label="候选间距"
          />
          <el-slider
            v-else
            v-model="form.line_spacing"
            :min="0"
            :max="24"
            size="small"
            aria-label="候选行距"
          />
        </div>
      </div>
    </section>

    <section class="theme-inspector panel">
      <div class="inspector-tabs-header" role="group" aria-label="主题设置">
        <button
          v-for="tab in tabs"
          :key="tab.key"
          type="button"
          class="inspector-tab"
          :aria-pressed="activeSettingTab === tab.key"
          :class="{ active: activeSettingTab === tab.key }"
          @click="activeSettingTab = tab.key"
        >
          <el-icon><component :is="tab.icon" /></el-icon>{{ tab.label }}
        </button>
        <el-input
          v-if="activeSettingTab === 'schemes'"
          v-model="schemeQuery"
          :prefix-icon="Search"
          class="scheme-search"
          size="small"
          clearable
          aria-label="搜索配色"
          :placeholder="`搜索 ${allSchemes.length} 套配色`"
        />
      </div>
      <div v-if="isLocked && activeScheme && activeSettingTab !== 'info'" class="copy-note">
        <span>「{{ activeScheme.label }}」的字体和布局可直接调整，修改颜色需先复制。</span>
        <el-button :icon="CopyDocument" link type="primary" @click="copyScheme(activeScheme)"
          >复制为自定义方案</el-button
        >
      </div>
      <div v-show="activeSettingTab === 'schemes'" class="theme-presets-section">
        <el-empty v-if="!visibleSchemes.length" description="没有匹配的配色" :image-size="48">
          <el-button size="small" @click="schemeQuery = ''">清空搜索</el-button>
        </el-empty>
        <div class="theme-bento-grid">
          <div
            v-for="scheme in visibleSchemes"
            :key="scheme.name"
            class="theme-bento-card"
            :class="{ active: scheme.isActive, 'is-system': scheme.isSystem }"
            @click="selectScheme(scheme)"
          >
            <div class="card-header">
              <div class="card-title-group">
                <button
                  type="button"
                  class="card-title"
                  :title="scheme.label"
                  :aria-pressed="scheme.isActive"
                  @click.stop="selectScheme(scheme)"
                >
                  {{ scheme.label }}
                </button>
              </div>

              <div class="card-badges">
                <span v-if="!scheme.isSystem" class="tag-pill custom">自定义</span>

                <el-button
                  v-if="scheme.isSystem || !scheme.name.startsWith('rime_studio_')"
                  link
                  class="card-btn-copy"
                  :aria-label="'复制并定制' + scheme.label"
                  title="复制并定制专属主题"
                  @click.stop="copyScheme(scheme)"
                >
                  <el-icon><CopyDocument /></el-icon>
                </el-button>
                <el-button
                  v-else
                  link
                  class="card-btn-del"
                  :aria-label="'删除' + scheme.label"
                  title="删除该自定义主题"
                  :disabled="studio.mutationBusy"
                  @click.stop="deleteCustomScheme(scheme)"
                >
                  <el-icon><Delete /></el-icon>
                </el-button>
              </div>
            </div>

            <!-- Mini live preview window inside card -->
            <div
              class="card-mini-preview"
              :style="{
                backgroundColor: rimeToCssColor(scheme.colors.back_color),
                borderColor: rimeToCssColor(scheme.colors.border_color),
              }"
            >
              <span
                class="mini-candidate mini-hilited"
                :style="{
                  backgroundColor: rimeToCssColor(scheme.colors.hilited_candidate_back_color),
                  color: rimeToCssColor(scheme.colors.hilited_candidate_text_color),
                }"
              >
                1. 雾凇
              </span>
              <span
                class="mini-candidate"
                :style="{ color: rimeToCssColor(scheme.colors.candidate_text_color) }"
              >
                2. 拼音
              </span>
            </div>

            <div class="card-footer">
              <div class="swatches-bar">
                <span
                  class="swatch-dot"
                  :title="`窗体: ${scheme.colors.back_color}`"
                  :style="{ background: rimeToCssColor(scheme.colors.back_color) }"
                />
                <span
                  class="swatch-dot"
                  :title="`高亮: ${scheme.colors.hilited_candidate_back_color}`"
                  :style="{
                    background: rimeToCssColor(scheme.colors.hilited_candidate_back_color),
                  }"
                />
                <span
                  class="swatch-dot"
                  :title="`文字: ${scheme.colors.candidate_text_color}`"
                  :style="{ background: rimeToCssColor(scheme.colors.candidate_text_color) }"
                />
              </div>

              <div class="card-status-indicator">
                <span v-if="scheme.isActive" class="active-badge">
                  <el-icon><Check /></el-icon> 使用中
                </span>
                <span v-else class="hover-apply-hint">点击应用</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Tab 1: Typography & Geometry -->
      <div v-if="activeSettingTab === 'geometry'" class="inspector-content">
        <div class="setting-card">
          <div class="setting-row">
            <div class="setting-lead">
              <strong>主题名称</strong>
              <span
                >配置标识 <code>{{ form.theme_name }}</code></span
              >
            </div>
            <div class="setting-control" style="width: 240px">
              <el-input
                v-model="schemeLabel"
                aria-label="主题名称"
                :maxlength="120"
                :disabled="isLocked"
                size="small"
                @blur="schemeLabel = schemeLabel.trim() || form.theme_name"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-lead">
              <strong>候选字体</strong>
              <span v-if="fontsUnavailable" role="status"
                >未能读取本机字体，可输入字体名称后按回车。</span
              >
              <span v-else>可从本机字体中选择，也可以输入字体名称后按回车。</span>
            </div>
            <div class="setting-control" style="width: 240px">
              <el-select
                v-model="form.font_face"
                value-on-clear=""
                :loading="loadingFonts"
                filterable
                clearable
                allow-create
                default-first-option
                size="small"
                placeholder="系统默认"
                aria-label="候选字体"
              >
                <el-option v-for="font in systemFonts" :key="font" :label="font" :value="font" />
              </el-select>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-lead">
              <strong>序号字体</strong>
              <span>留空时使用候选字体。</span>
            </div>
            <div class="setting-control" style="width: 240px">
              <el-select
                v-model="form.label_font_face"
                value-on-clear=""
                :loading="loadingFonts"
                filterable
                clearable
                allow-create
                default-first-option
                size="small"
                placeholder="跟随候选字体"
                aria-label="序号字体"
              >
                <el-option v-for="font in systemFonts" :key="font" :label="font" :value="font" />
              </el-select>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-lead">
              <strong>字号</strong>
              <span>候选文字和序号的字号，单位为磅。</span>
            </div>
            <div class="setting-control flex-gap">
              <div class="input-labeled">
                <span class="sub-label">候选字号</span>
                <el-input-number
                  v-model="form.font_point"
                  aria-label="候选文字字号"
                  :min="10"
                  :max="32"
                  size="small"
                  :value-on-clear="11"
                />
              </div>
              <div class="input-labeled">
                <span class="sub-label">序号字号</span>
                <el-input-number
                  v-model="form.label_font_point"
                  aria-label="序号字号"
                  :min="8"
                  :max="28"
                  size="small"
                  :value-on-clear="10"
                />
              </div>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-lead">
              <strong>内边距与行距</strong>
              <span>边框内边距高宽及候选词之间的垂直行距</span>
            </div>
            <div class="setting-control flex-gap">
              <div class="input-labeled">
                <span class="sub-label">边框高度</span>
                <el-input-number
                  v-model="form.border_height"
                  aria-label="边框高度"
                  :min="0"
                  :max="24"
                  size="small"
                  :value-on-clear="0"
                />
              </div>
              <div class="input-labeled">
                <span class="sub-label">边框宽度</span>
                <el-input-number
                  v-model="form.border_width"
                  aria-label="边框宽度"
                  :min="0"
                  :max="24"
                  size="small"
                  :value-on-clear="0"
                />
              </div>
              <div class="input-labeled">
                <span class="sub-label">行距</span>
                <el-input-number
                  v-model="form.line_spacing"
                  aria-label="行距"
                  :min="0"
                  :max="24"
                  size="small"
                  :value-on-clear="0"
                />
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Tab 2: Color Palette Micro-tuning -->
      <div v-if="activeSettingTab === 'colors'" class="inspector-content">
        <div class="palette-grid">
          <div v-for="field in colorFields" :key="field.key" class="palette-field-card">
            <div class="palette-info">
              <span class="palette-label">{{ field.label }}</span>
              <code class="palette-hex">{{ form[field.key] }}</code>
            </div>
            <div class="palette-picker-wrap">
              <el-color-picker
                :model-value="rimeToCssColor(form[field.key])"
                :aria-label="field.label"
                show-alpha
                color-format="hex"
                size="default"
                :disabled="isLocked"
                @update:model-value="setColor(field.key, $event)"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- Tab 3: Config Persistence Info -->
      <div v-show="activeSettingTab === 'info'" class="inspector-content">
        <div class="setting-card">
          <div class="setting-row">
            <div class="setting-lead">
              <strong>配置目标文件</strong>
              <span>保存时写入小狼毫外观配置和自定义配色</span>
            </div>
            <div class="setting-control">
              <div class="path-chip">
                <el-icon><Brush /></el-icon>
                <span>{{
                  env?.user_dir ? `${env.user_dir}\\weasel.custom.yaml` : "等待扫描 Rime 目录"
                }}</span>
              </div>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-lead">
              <strong>保存范围</strong>
              <span>保留其他自定义配置</span>
            </div>
            <div class="setting-control" style="max-width: 480px">
              <p class="helper-text" style="margin: 0">
                保存时更新候选窗样式和自定义配色。可先点击「预览变更」查看将写入的内容。
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Theme Export / Import Dialog -->
    <el-dialog
      v-model="showThemeExportDialog"
      title="导入 / 导出主题配色 JSON"
      width="540px"
      append-to-body
      top="6vh"
      :close-on-click-modal="false"
    >
      <p style="font-size: 13px; color: var(--color-muted); margin-bottom: 10px">
        复制当前配色，或粘贴 JSON 导入为新的自定义方案。未指定的颜色沿用当前配色。
      </p>
      <el-input
        v-model="themeExportText"
        aria-label="配色 JSON"
        type="textarea"
        :rows="12"
        placeholder="{ ... }"
        style="font-family: var(--font-mono)"
        @input="importError = ''"
      />
      <p v-if="importError" role="alert" class="import-error">{{ importError }}</p>
      <template #footer>
        <el-button @click="showThemeExportDialog = false">关闭</el-button>
        <el-button :disabled="!themeExportText.trim()" @click="copyThemeJson">复制 JSON</el-button>
        <el-button type="primary" @click="importCustomThemeJson">导入配色</el-button>
      </template>
    </el-dialog>

    <!-- Diff Preview Dialog -->
    <el-dialog v-model="showPreviewDialog" title="外观配置变更差异预览" width="760px">
      <div class="config-preview-dialog">
        <p class="helper-text">
          保存前可确认将写入 weasel.custom.yaml 的差异。未知 patch 键将始终保留。
        </p>
        <div v-if="configPreview?.files.some((file) => file.changed)" class="config-preview-list">
          <section
            v-for="file in configPreview.files"
            :key="file.name"
            class="config-preview-file"
            :class="{ unchanged: !file.changed }"
          >
            <header>
              <strong>{{ file.name }}</strong>
              <el-tag :type="file.changed ? 'warning' : 'success'" effect="light" size="small">
                {{ file.changed ? "将更新" : "无变化" }}
              </el-tag>
            </header>
            <pre v-if="file.changed"><span
              v-for="(line, index) in file.diff_lines"
              :key="`${file.name}-${index}`"
              :class="diffLineClass(line)"
            >{{ line }}</span></pre>
          </section>
        </div>
        <el-empty v-else description="没有检测到配置变更" :image-size="64" />
      </div>
      <template #footer>
        <el-button @click="showPreviewDialog = false">关闭</el-button>
        <el-button
          type="primary"
          @click="
            showPreviewDialog = false;
            saveAppearance(false);
          "
        >
          保存
        </el-button>
      </template>
    </el-dialog>
  </SettingsPage>
</template>

<style scoped>
.appearance-workshop {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

/* Hero Header */
.appearance-hero-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 16px;
  padding: 16px 20px;
}

.hero-left {
  display: flex;
  align-items: center;
  gap: 14px;
}

.hero-badge {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  background: var(--brand-50, #eff6ff);
  color: var(--brand-600, #2563eb);
  border: 1px solid var(--brand-200, #bfdbfe);
  border-radius: var(--radius-full);
  font-size: 11px;
  font-weight: 800;
  letter-spacing: 0.05em;
}

html[data-theme="dark"] .hero-badge {
  background: rgba(37, 99, 235, 0.15);
  border-color: rgba(59, 130, 246, 0.3);
  color: var(--brand-300);
}

.hero-title-wrap {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.hero-title {
  margin: 0;
  font-size: 17px;
  font-weight: 800;
  color: var(--ink-900);
  letter-spacing: -0.02em;
}

.hero-subtitle {
  margin: 0;
  font-size: 12px;
  color: var(--color-muted);
}

.hero-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.status-capsule {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 12px;
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-full);
  font-size: 12px;
}

.status-capsule .pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--emerald-500, #10b981);
  box-shadow: 0 0 6px rgba(16, 185, 129, 0.5);
}

.status-capsule.dirty .pulse-dot {
  background: var(--amber-500, #f59e0b);
  box-shadow: 0 0 6px rgba(245, 158, 11, 0.5);
}

.capsule-name {
  color: var(--ink-800);
  font-weight: 700;
}

.capsule-tag {
  font-size: 11px;
  color: var(--color-muted);
}

.capsule-dirty-tag {
  font-size: 11px;
  color: var(--amber-600, #d97706);
  font-weight: 600;
}

.deploy-cta {
  box-shadow: 0 4px 14px rgba(37, 99, 235, 0.25);
}

/* Stage Panel */
.theme-stage-panel {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 0;
}

.stage-backdrop-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 16px;
  background: var(--color-surface-soft);
  border-bottom: 1px solid var(--color-line-soft);
}

.backdrop-kicker {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-600);
}

.backdrop-controls {
  display: flex;
  gap: 6px;
}

.backdrop-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-full);
  font-size: 11px;
  font-weight: 600;
  color: var(--ink-600);
  cursor: pointer;
  transition: all var(--transition-fast);
}

.backdrop-pill:hover {
  background: var(--color-surface-hover);
  color: var(--accent-readable);
}

.backdrop-pill.active {
  background: var(--color-accent-soft);
  border-color: var(--brand-400, #60a5fa);
  color: var(--accent-readable);
  font-weight: 700;
}

/* Canvas Backdrops */
.stage-canvas {
  min-height: 148px;
  max-height: max(210px, 40vh);
  overflow: auto;
  display: flex;
  align-items: safe center;
  justify-content: safe center;
  padding: 28px 20px;
  position: relative;
  transition: background 0.3s ease;
}

.canvas-backdrop-light {
  background-color: #f1f5f9;
  background-image: radial-gradient(rgba(15, 23, 42, 0.08) 1px, transparent 1px);
  background-size: 16px 16px;
}

.canvas-backdrop-dark {
  background-color: #0f172a;
  background-image: radial-gradient(rgba(255, 255, 255, 0.08) 1px, transparent 1px);
  background-size: 16px 16px;
}

.canvas-backdrop-mesh {
  background:
    radial-gradient(at 15% 20%, rgba(99, 102, 241, 0.3) 0px, transparent 55%),
    radial-gradient(at 85% 80%, rgba(236, 72, 153, 0.25) 0px, transparent 55%),
    linear-gradient(135deg, #1e1b4b 0%, #0f172a 100%);
}

.stage-weasel-container {
  display: flex;
  flex-shrink: 0;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
}

.stage-inline-preedit {
  display: flex;
  align-items: center;
  font-family: var(--font-mono);
  background: rgba(0, 0, 0, 0.05);
  padding: 2px 6px;
  border-radius: 4px;
}

html[data-theme="dark"] .stage-inline-preedit {
  background: rgba(255, 255, 255, 0.08);
}

.preedit-caret {
  display: inline-block;
  width: 2px;
  height: 1.1em;
  background: var(--brand-500);
  margin-left: 2px;
  animation: blink-caret 1s steps(1) infinite;
}

@keyframes blink-caret {
  50% {
    opacity: 0;
  }
}

.stage-candidate-box {
  box-shadow:
    0 16px 36px -8px rgba(0, 0, 0, 0.25),
    0 0 0 1px rgba(0, 0, 0, 0.04);
  transition: all 0.2s ease;
}

.stage-candidates-list {
  display: flex;
  align-items: center;
  white-space: nowrap;
}

.stage-candidates-list.layout-vertical {
  flex-direction: column;
  align-items: flex-start;
}

.candidate-item {
  display: inline-block;
  font-weight: 500;
}

/* Stage Knobs Bar */
.stage-knobs-bar {
  display: grid;
  grid-template-columns: auto auto 1px repeat(3, minmax(0, 1fr));
  align-items: center;
  gap: 12px 18px;
  padding: 12px 22px 12px 16px;
  background: var(--color-surface);
  border-top: 1px solid var(--color-line-soft);
}

.knob-group {
  display: flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
}

.knob-label {
  font-size: 11px;
  font-weight: 700;
  color: var(--ink-600);
}

.knob-divider {
  width: 1px;
  height: 20px;
  background: var(--color-line-soft);
}

.theme-stage-panel {
  container-type: inline-size;
}
@container (max-width: 855px) {
  .stage-knobs-bar {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }
  .knob-group {
    grid-column: span 3;
  }
  .knob-divider {
    display: none;
  }
  .slider-knob {
    grid-column: span 2;
  }
}

.slider-knob {
  min-width: 0;
  gap: 12px;
}

.slider-knob :deep(.el-slider) {
  --el-slider-height: 4px;
}

/* Theme Presets Section */
.theme-presets-section {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 16px 20px;
}

.copy-note {
  display: flex;
  gap: 10px;
  align-items: center;
  flex-wrap: wrap;
  padding: 12px 20px 0;
  font-size: 12px;
  color: var(--ink-700);
}
.copy-note .el-button {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.current-scheme {
  max-width: min(350px, 30vw);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.theme-bento-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: 12px;
}

.theme-bento-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-md);
  cursor: pointer;
  transition: all var(--transition-fast);
  position: relative;
}

.theme-bento-card:hover {
  transform: translateY(-2px);
  border-color: var(--brand-300);
  box-shadow: var(--shadow-sm);
}

.theme-bento-card.active {
  border-color: var(--brand-500);
  box-shadow:
    0 0 0 1px var(--brand-500),
    0 4px 14px rgba(37, 99, 235, 0.12);
  background: linear-gradient(180deg, var(--brand-50, #f8fafc) 0%, var(--color-surface) 100%);
}

html[data-theme="dark"] .theme-bento-card.active {
  background: linear-gradient(180deg, rgba(37, 99, 235, 0.12) 0%, var(--color-surface) 100%);
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 8px;
}

.card-title-group {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.card-title {
  border: none;
  padding: 0;
  text-align: left;
  background: transparent;
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
  font-size: 13px;
  font-weight: 750;
  color: var(--ink-900);
}
.import-error {
  color: var(--el-color-danger);
  overflow-wrap: anywhere;
}

.card-id {
  font-size: 10px;
  color: var(--color-muted);
  font-family: var(--font-mono);
}

.card-badges {
  display: flex;
  align-items: center;
  gap: 4px;
}

.tag-pill {
  font-size: 10px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: var(--radius-full);
}

.tag-pill.system {
  background: var(--color-surface-soft);
  color: var(--ink-500);
  border: 1px solid var(--color-line-soft);
}

.tag-pill.custom {
  background: var(--indigo-50, #eef2ff);
  color: var(--indigo-600, #4f46e5);
  border: 1px solid var(--indigo-200, #c7d2fe);
}

html[data-theme="dark"] .tag-pill.custom {
  background: rgba(99, 102, 241, 0.15);
  border-color: rgba(99, 102, 241, 0.3);
  color: #a5b4fc;
}

.card-btn-copy,
.card-btn-del {
  padding: 2px !important;
  font-size: 12px;
  color: var(--ink-400);
}

.card-btn-copy:hover {
  color: var(--accent-readable);
}

.card-btn-del:hover {
  color: var(--red-500);
}

/* Card mini preview simulation */
.card-mini-preview {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  border-width: 1px;
  border-style: solid;
  font-size: 12px;
  box-shadow: var(--shadow-xs);
}

.mini-candidate {
  font-size: 11px;
  font-weight: 600;
}

.mini-hilited {
  padding: 1px 5px;
  border-radius: 3px;
}

.card-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  border-top: 1px solid var(--color-line-soft);
  padding-top: 8px;
}

.swatches-bar {
  display: flex;
  gap: 4px;
}

.swatch-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 1px solid rgba(0, 0, 0, 0.1);
}

.active-badge {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11px;
  font-weight: 700;
  color: var(--accent-readable);
}

.hover-apply-hint {
  font-size: 11px;
  color: var(--color-muted);
  opacity: 0;
  transition: opacity var(--transition-fast);
}

.theme-bento-card:hover .hover-apply-hint {
  opacity: 1;
}

/* Inspector */
.theme-inspector {
  padding: 0;
  overflow: hidden;
}

.inspector-tabs-header {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  padding-right: 14px;
  border-bottom: 1px solid var(--color-line-soft);
  background: var(--color-surface-soft);
}
.inspector-tabs-header .scheme-search {
  margin: 4px 0 4px auto;
  width: clamp(168px, 20vw, 240px);
}

.inspector-tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 12px 16px;
  background: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  font-size: 13px;
  font-weight: 650;
  color: var(--ink-600);
  cursor: pointer;
  transition: all var(--transition-fast);
}

.inspector-tab:hover {
  color: var(--accent-readable);
}

.inspector-tab.active {
  color: var(--accent-readable);
  border-bottom-color: var(--brand-600);
  background: var(--color-surface);
}

.inspector-content {
  padding: 20px;
}
.inspector-content .setting-lead {
  display: grid;
  gap: 4px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.inspector-content .setting-lead > span {
  color: var(--ink-600);
  font-size: 12px;
  line-height: 1.5;
}
.inspector-content .setting-control {
  min-width: 0;
}

.flex-gap {
  display: flex;
  gap: 12px;
}

.input-labeled {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.sub-label {
  font-size: 10px;
  font-weight: 700;
  color: var(--ink-500);
}

/* Palette Grid */
.palette-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 12px;
}

.palette-field-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 14px;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-sm);
  transition: border-color var(--transition-fast);
}

.palette-field-card:hover {
  border-color: var(--brand-300);
}

.palette-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.palette-label {
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-800);
}

.palette-hex {
  font-size: 11px;
  color: var(--color-muted);
  font-family: var(--font-mono);
}
</style>
