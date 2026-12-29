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
import CandidatePreview from "../components/common/CandidatePreview.vue";
import {
  compactLayout,
  layoutFields,
  layoutName,
  exportableLayout,
  previewLayout,
  sizes,
  type CandidateLayout,
  type LayoutKey,
} from "../appearance/candidateLayout";
import { colorFields, presets } from "../appearance/schemes";
import { availableThemeName, parseThemeJson } from "../appearance/themeTransfer";
import { cssToRimeColor, rimeToCssColor } from "../utils/rimeColor";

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
const backdrops = [
  { key: "mist", title: "山岚背景", icon: Picture },
  { key: "light", title: "浅色背景", icon: Sunny },
  { key: "dark", title: "深色背景", icon: Moon },
] as const;
const backdropMode = ref<(typeof backdrops)[number]["key"]>("mist");
const compareSaved = ref(false);
const showComments = ref(false);
const followCompact = ref(true);
const fontFields = [
  { key: "font_face", label: "候选字体", placeholder: "系统默认" },
  { key: "label_font_face", label: "序号字体", placeholder: "跟随候选字体" },
] as const;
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
// A profile can retain an earlier palette under the same ID. Only an
// explicit selection should replace it, and resizing must keep its colors.
const updatedPreset = computed(() => {
  const selected = activeScheme.value;
  if (!selected?.isSystem) return undefined;
  return colorFields.some(
    ({ key }) =>
      rimeToCssColor(form[key]).toLowerCase() !==
      rimeToCssColor(selected.colors[key]).toLowerCase(),
  )
    ? selected
    : undefined;
});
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
  ...compactLayout,
  layout_customized: false,
  theme_name: presets[0].name,
  ...presets[0].colors,
  font_face: "",
  label_font_face: "",
  page_size: 7,
  switch_key: "shift",
  horizontal: true,
  inline_preedit: true,
  candidate_format: "%c.%@",
});
const dimensions = computed(() => previewLayout(form));

function changeSize(layout: CandidateLayout) {
  Object.assign(form, layout);
  followCompact.value = false;
  compareSaved.value = false;
}

function changeDimension(key: LayoutKey, value: number | undefined) {
  if (value === undefined || !Number.isInteger(value)) return;
  form[key] = value;
  followCompact.value = false;
}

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

function setColor(key: (typeof colorFields)[number]["key"], value: string | null) {
  if (!value) return;
  form[key] = cssToRimeColor(value);
}

function applyConfig(config: AppearanceConfig) {
  programmaticChange = true;
  Object.assign(form, config);
  followCompact.value = !config.layout_customized;
  compareSaved.value = false;
  nextTick(() => {
    programmaticChange = false;
  });
}

function applyPreset(preset: (typeof presets)[number], useCompact = followCompact.value) {
  programmaticChange = true;
  form.theme_name = preset.name;
  Object.assign(form, preset.colors);
  if (useCompact) Object.assign(form, compactLayout);
  compareSaved.value = false;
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
    applyPreset(presets[0], false);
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
const previewConfig = computed(() =>
  compareSaved.value && dirty.value ? document.savedSnapshot() : form,
);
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
      applyPreset(preset, !dirty.value && followCompact.value);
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
  compareSaved.value = false;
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
const exportedLayout = computed(() => exportableLayout(form));
const skippedDimensions = computed(() =>
  layoutFields.filter((field) => !(field.key in exportedLayout.value)).map((field) => field.label),
);

function openThemeExport() {
  importError.value = "";
  themeExportText.value = JSON.stringify(
    {
      theme_name: form.theme_name,
      label: schemeLabel.value,
      layout_version: 2,
      ...exportedLayout.value,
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
      colors: {
        ...colorsFromConfig(form),
        // Old exports had no independent number colors.
        ...(colors.candidate_text_color && { label_color: colors.candidate_text_color }),
        ...(colors.hilited_candidate_text_color && {
          hilited_label_color: colors.hilited_candidate_text_color,
        }),
        ...colors,
      },
    };
    customSchemes.value.push(scheme);
    schemeQuery.value = "";
    selectScheme(scheme);
    Object.assign(form, layout);
    if (Object.keys(layout).length) followCompact.value = false;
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
  () => {
    compareSaved.value = false;
    markEdited();
  },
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
      <div class="current-scheme" :title="form.theme_name">
        <i
          :style="{
            background: rimeToCssColor(form.back_color),
            color: rimeToCssColor(form.hilited_candidate_back_color),
          }"
        />
        <strong>{{ schemeLabel || form.theme_name }}</strong>
        <span>{{ layoutName(form) || "自定义尺寸" }}</span>
        <button
          v-if="updatedPreset"
          class="compare"
          type="button"
          title="已保存的配色与内置预设不同。只替换颜色，保留当前尺寸。"
          @click="applyPreset(updatedPreset, false)"
        >
          使用新版配色
        </button>
      </div>
      <div class="studio-page-header-actions">
        <TypingSandbox :appearance="form" />
        <el-button :icon="Download" @click="openThemeExport">导入 / 导出</el-button>
        <el-button :icon="View" :loading="previewing" @click="previewAppearance"
          >预览变更</el-button
        >
      </div>
    </div>

    <div class="appearance-split">
      <section
        class="preview-pane panel"
        :class="{ vertical: previewConfig.horizontal === false }"
        aria-label="候选窗外观"
      >
        <header class="preview-head">
          <strong>{{ compareSaved ? "已保存的外观" : "候选窗预览" }}</strong>
          <button
            v-if="dirty"
            type="button"
            class="compare"
            :aria-pressed="compareSaved"
            @click="compareSaved = !compareSaved"
          >
            {{ compareSaved ? "返回修改" : "对比已保存" }}
          </button>
          <button
            class="comment-toggle"
            type="button"
            :aria-pressed="showComments"
            aria-label="示例注释"
            :disabled="previewConfig.comment_font_point === 0"
            :title="
              previewConfig.comment_font_point === 0
                ? '注释字号为 0，已隐藏'
                : '前两个示例词显示注释'
            "
            @click="showComments = !showComments"
          >
            注释
          </button>
          <div class="backdrops" role="group" aria-label="预览背景">
            <button
              v-for="bg in backdrops"
              :key="bg.key"
              type="button"
              :aria-pressed="backdropMode === bg.key"
              :title="bg.title"
              :aria-label="bg.title"
              @click="backdropMode = bg.key"
            >
              <el-icon><component :is="bg.icon" /></el-icon>
            </button>
          </div>
        </header>
        <CandidatePreview
          :appearance="previewConfig"
          :backdrop="backdropMode"
          :comments="showComments"
        />
        <div class="layout-controls">
          <div class="dimension-title">
            <strong>候选窗尺寸</strong>
            <span
              >{{ form.font_point }} pt 候选 ·
              {{ form.label_font_point ? form.label_font_point + " pt 序号" : "隐藏序号" }} ·
              {{ form.candidate_spacing }} px 间距</span
            >
          </div>
          <div class="sizes" role="group" aria-label="候选窗尺寸">
            <button
              v-for="size in sizes"
              :key="size.label"
              type="button"
              :aria-pressed="layoutName(form) === size.label"
              :aria-label="size.label"
              :title="size.label + ' · ' + size.layout.font_point + ' pt'"
              @click="changeSize(size.layout)"
            >
              <span>{{ size.label }}</span>
              <small>{{ size.layout.font_point }} pt</small>
            </button>
          </div>
          <div class="orientation">
            <div>
              <span>排列方向</span>
              <el-segmented
                v-model="form.horizontal"
                aria-label="排列方向"
                block
                :options="[
                  { label: '横排', value: true },
                  { label: '竖排', value: false },
                ]"
              />
            </div>
            <div>
              <span>拼音位置</span>
              <el-segmented
                v-model="form.inline_preedit"
                aria-label="拼音位置"
                block
                :options="[
                  { label: '光标处', value: true },
                  { label: '候选窗', value: false },
                ]"
              />
            </div>
          </div>
          <div v-if="dimensions.hidden" class="layout-note" role="status">
            当前为负留白，小狼毫会隐藏候选窗。可选择尺寸恢复显示。
          </div>
          <div
            v-else-if="dimensions.candidateGap !== form.candidate_spacing"
            class="layout-note"
            role="status"
          >
            受高亮留白影响，实际候选间距为 {{ dimensions.candidateGap }} px。
          </div>
        </div>
      </section>

      <section class="theme-inspector panel" aria-label="主题编辑">
        <div class="inspector-tabs" role="group" aria-label="主题设置">
          <button
            v-for="tab in tabs"
            :key="tab.key"
            type="button"
            :aria-pressed="activeSettingTab === tab.key"
            @click="activeSettingTab = tab.key"
          >
            <el-icon><component :is="tab.icon" /></el-icon>{{ tab.label }}
          </button>
        </div>
        <div v-show="activeSettingTab === 'schemes'" class="theme-presets">
          <div class="scheme-tools">
            <el-input
              v-model="schemeQuery"
              clearable
              placeholder="搜索配色方案"
              aria-label="搜索配色方案"
              :prefix-icon="Search"
            />
            <el-checkbox v-model="followCompact" title="选择内置方案时，同时使用紧凑尺寸"
              >预设使用紧凑尺寸</el-checkbox
            >
          </div>
          <div class="scheme-grid" tabindex="0" role="group" aria-label="配色方案列表">
            <article
              v-for="scheme in visibleSchemes"
              :key="scheme.name"
              class="scheme"
              :class="{ selected: scheme.isActive && !updatedPreset }"
            >
              <button
                class="scheme-choose"
                type="button"
                :aria-label="'选用' + scheme.label"
                :title="scheme.label"
                :aria-pressed="scheme.isActive && !updatedPreset"
                @click="selectScheme(scheme)"
              >
                <span
                  class="scheme-sample"
                  :style="{
                    backgroundColor: rimeToCssColor(scheme.colors.back_color),
                    color: rimeToCssColor(scheme.colors.candidate_text_color),
                    borderColor: rimeToCssColor(scheme.colors.border_color),
                  }"
                >
                  <span
                    :style="{
                      backgroundColor: rimeToCssColor(scheme.colors.hilited_candidate_back_color),
                      color: rimeToCssColor(scheme.colors.hilited_candidate_text_color),
                    }"
                  >
                    <small :style="{ color: rimeToCssColor(scheme.colors.hilited_label_color) }"
                      >1</small
                    >中
                  </span>
                  <span
                    ><small :style="{ color: rimeToCssColor(scheme.colors.label_color) }">2</small
                    >种</span
                  >
                  <span
                    ><small :style="{ color: rimeToCssColor(scheme.colors.label_color) }">3</small
                    >重</span
                  >
                </span>
                <span class="scheme-label"
                  ><el-icon v-if="scheme.isActive && !updatedPreset"><Check /></el-icon
                  >{{ scheme.label || scheme.name }}</span
                >
              </button>
              <div class="scheme-tools-mini">
                <button
                  type="button"
                  title="复制为自定义方案"
                  :aria-label="'复制' + scheme.label"
                  @click="copyScheme(scheme)"
                >
                  <el-icon><CopyDocument /></el-icon>
                </button>
                <button
                  v-if="!scheme.isSystem && scheme.name.startsWith('rime_studio_')"
                  type="button"
                  title="删除自定义方案"
                  :aria-label="'移除' + scheme.label"
                  @click="deleteCustomScheme(scheme)"
                >
                  <el-icon><Delete /></el-icon>
                </button>
              </div>
            </article>
            <div v-if="!visibleSchemes.length" class="empty-schemes">
              没有匹配的配色
              <el-button link type="primary" @click="schemeQuery = ''">清空搜索</el-button>
            </div>
          </div>
        </div>
        <div v-if="activeSettingTab === 'geometry'" class="inspector-content">
          <div v-if="!isLocked" class="font-line">
            <span>主题名称</span>
            <el-input
              v-model="schemeLabel"
              maxlength="120"
              aria-label="主题名称"
              @blur="schemeLabel = schemeLabel.trim() || form.theme_name"
            />
          </div>
          <div v-for="field in fontFields" :key="field.key" class="font-line">
            <span>{{ field.label }}</span>
            <el-select
              v-model="form[field.key]"
              value-on-clear=""
              :loading="loadingFonts"
              filterable
              clearable
              allow-create
              default-first-option
              :placeholder="field.placeholder"
              :aria-label="field.label"
              :title="form[field.key]"
            >
              <el-option v-for="font in systemFonts" :key="font" :label="font" :value="font" />
            </el-select>
          </div>
          <p v-if="fontsUnavailable" role="status" class="helper-text">
            未能读取本机字体，可输入字体名称后按回车。
          </p>
          <div class="dimensions-grid">
            <div v-for="field in layoutFields" :key="field.key" class="dimension">
              <span
                >{{ field.label }} <small>{{ field.unit }}</small></span
              >
              <el-input-number
                :model-value="form[field.key]"
                :min="Math.min(field.min, form[field.key])"
                :max="Math.max(field.max, form[field.key])"
                :precision="0"
                :aria-label="field.label"
                :value-on-clear="form[field.key]"
                controls-position="right"
                @change="changeDimension(field.key, $event)"
              />
            </div>
          </div>
          <p class="helper-text">序号和注释字号设为 0 时隐藏。间距会随高亮留白自动调整。</p>
        </div>
        <div v-if="activeSettingTab === 'colors'" class="inspector-content">
          <div v-if="isLocked && activeScheme" class="copy-note">
            <span>复制内置方案后即可调色。</span>
            <el-button
              :icon="CopyDocument"
              size="small"
              @click="copyScheme({ ...activeScheme, colors: colorsFromConfig(form) })"
              >复制并编辑</el-button
            >
          </div>
          <div class="palette-grid">
            <div v-for="field in colorFields" :key="field.key" class="palette-field">
              <el-color-picker
                :model-value="rimeToCssColor(form[field.key])"
                :aria-label="field.label"
                show-alpha
                color-format="hex"
                :disabled="isLocked"
                @update:model-value="setColor(field.key, $event)"
              />
              <div>
                <span>{{ field.label }}</span><code>{{ form[field.key] }}</code>
              </div>
            </div>
          </div>
        </div>
        <div v-if="activeSettingTab === 'info'" class="inspector-content scope-help">
          <strong>外观配置文件</strong>
          <code>{{
            env?.user_dir ? env.user_dir + "\\weasel.custom.yaml" : "等待扫描 Rime 目录"
          }}</code>
          <strong>保存内容</strong>
          <p>保存本页修改过的候选窗样式和配色。每页词数与输入方案可在「快速设置」调整。</p>
          <strong>切换预设</strong>
          <p>
            勾选「预设使用紧凑尺寸」后，选择内置配色会一起应用紧凑尺寸。手动调整尺寸后，切换配色会保留你的布局。
          </p>
          <strong>应用到小狼毫</strong>
          <p>
            先用「预览变更」检查文件差异，再选择「保存并部署」。示例词只用于预览，实际显示受系统字体、缩放和输入方案影响。
          </p>
        </div>
      </section>
    </div>

    <SettingsSaveBar
      v-if="dirty || document.saving.value || !studio.hasDeployer"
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
      <p v-if="skippedDimensions.length" class="helper-text">
        {{ skippedDimensions.join("、") }}超出编辑范围，未包含在导出的布局中。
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
  --air: clamp(12px, 1.4vw, 20px);
  --tab-selected: var(--accent-readable);
  gap: 14px;
  max-width: 1340px;
  height: 100%;
  container-type: inline-size;
}
.current-scheme,
.backdrops,
.preview-head,
.scheme-tools,
.scheme-tools-mini,
.copy-note,
.dimension-title,
.palette-field,
.font-line,
.scheme-sample,
.empty-schemes {
  display: flex;
  align-items: center;
  gap: 8px;
}
.current-scheme {
  min-width: 0;
  flex: 1;
  font-size: 12px;
  color: var(--ink-500);
}
.current-scheme i {
  flex: none;
  width: 25px;
  height: 25px;
  border-radius: 8px;
  border: 1px solid var(--color-line);
  display: grid;
  place-items: center;
}
.current-scheme i::before {
  content: "";
  width: 11px;
  height: 11px;
  background: currentColor;
  border-radius: 4px;
}
.current-scheme strong,
.scheme-label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.current-scheme strong {
  color: var(--ink-900);
  font-size: 16px;
  font-weight: 650;
}
.current-scheme > span {
  flex: none;
}
.studio-page-header-actions .el-button {
  margin-left: 0;
}
.appearance-split {
  display: grid;
  grid-template-columns: minmax(0, 1.12fr) minmax(344px, 1fr);
  gap: var(--air);
  /* Let the save bar and banners occupy their measured size at any DPI. */
  flex: 1 0 390px;
  min-height: 390px;
  max-height: 810px;
}
.appearance-workshop > .studio-page-actionbar,
.appearance-workshop > .settings-save-bar {
  flex: none;
}
.preview-pane,
.theme-inspector {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  padding: 0;
}
.preview-head {
  padding: 0 var(--air);
  height: 48px;
  flex: none;
  border-bottom: 1px solid var(--color-line-soft);
}
.preview-head strong {
  font-size: 14px;
  color: var(--ink-900);
}
.comment-toggle {
  margin-left: auto;
  font-size: 12px;
  border: 0;
  padding: 4px 7px;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-600);
}
.comment-toggle:enabled:is(:hover, [aria-pressed="true"]) {
  color: var(--accent-readable);
  background: var(--brand-50);
}
.comment-toggle:disabled {
  color: var(--ink-400);
}
.backdrops {
  gap: 3px;
}
.appearance-workshop button:not(.el-button) {
  cursor: pointer;
}
.compare,
.backdrops button,
.scheme-tools-mini button,
.inspector-tabs button,
.scheme-choose {
  color: var(--ink-500);
  background: transparent;
  border: 0;
  padding: 0;
}
.compare {
  color: var(--tab-selected);
  font-size: 12px;
  margin-left: 4px;
}
.current-scheme .compare {
  flex: none;
  white-space: nowrap;
}
.compare:hover {
  text-decoration: underline;
}
.backdrops button,
.scheme-tools-mini button {
  border-radius: 6px;
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  font-size: 15px;
}
.backdrops button:is(:hover, [aria-pressed="true"]),
.scheme-tools-mini button:hover {
  color: var(--tab-selected);
  background: var(--brand-50);
}
.preview-pane .sample-preview {
  --preview-height: 100px;
  flex: 1;
}
.layout-controls {
  padding: 0 var(--air) var(--air);
  color: var(--ink-800);
  font-size: 13px;
}
.dimension-title {
  padding: 14px 0 10px;
  border-top: 1px solid var(--color-line-soft);
  justify-content: space-between;
}
.dimension-title span,
.dimension small,
.sizes small {
  color: var(--ink-500);
  font-variant-numeric: tabular-nums;
  font-size: 12px;
}
.sizes,
.orientation,
.palette-grid,
.dimensions-grid {
  display: grid;
  gap: 10px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.sizes {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.sizes button {
  display: flex;
  justify-content: center;
  align-items: baseline;
  gap: 6px;
  font-size: 13px;
  padding: 9px 4px;
  background: var(--color-surface);
  border-radius: 8px;
  color: var(--ink-800);
  border: 1px solid var(--color-line);
}
.sizes button:hover,
.scheme:hover {
  border-color: var(--brand-400);
}
.sizes button[aria-pressed="true"],
.scheme.selected {
  background: var(--brand-50);
  border-color: var(--tab-selected);
  box-shadow: inset 0 0 0 0.5px var(--tab-selected);
}
.sizes button[aria-pressed="true"],
.sizes button[aria-pressed="true"] small,
.selected .scheme-label {
  color: var(--tab-selected);
  font-weight: 600;
}
.orientation {
  gap: var(--air);
  margin-top: var(--air);
}
.orientation span {
  display: block;
  margin-bottom: 7px;
}
.layout-note,
.import-error {
  margin: 9px 0 0;
  color: var(--el-color-warning);
  font-size: 12px;
}
.import-error {
  color: var(--el-color-danger);
}
.inspector-tabs {
  display: flex;
  align-items: stretch;
  flex: none;
  height: 48px;
  border-bottom: 1px solid var(--color-line);
  padding: 0 6px;
}
.inspector-tabs button {
  position: relative;
  white-space: nowrap;
  flex: auto;
  font-size: 13px;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
}
.inspector-tabs button:hover,
.inspector-tabs button[aria-pressed="true"] {
  color: var(--tab-selected);
}
.inspector-tabs button[aria-pressed="true"] {
  font-weight: 600;
}
.inspector-tabs button[aria-pressed="true"]::after {
  content: "";
  position: absolute;
  inset: auto 12% -1px;
  height: 2px;
  border-radius: 2px;
  background: currentColor;
}
.theme-presets {
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.scheme-tools {
  padding: 12px var(--air);
  gap: 14px;
}
.scheme-tools .el-checkbox {
  margin: 0;
}
.scheme-tools :deep(.el-checkbox__label) {
  font-size: 12px;
  padding-left: 6px;
}
.scheme-grid,
.inspector-content {
  padding: var(--air);
  overflow: auto;
  scrollbar-width: thin;
  scrollbar-gutter: stable;
  overscroll-behavior: contain;
}
.scheme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(141px, 1fr));
  grid-auto-rows: max-content;
  align-content: start;
  padding-top: 2px;
  gap: 10px;
}
.scheme-grid:focus-visible {
  outline-offset: -3px;
}
.scheme {
  position: relative;
  border-radius: 10px;
  overflow: hidden;
  border: 1px solid var(--color-line);
  transition: border-color 140ms;
}
.scheme-choose {
  width: 100%;
  text-align: left;
  padding: 8px;
  display: grid;
  gap: 9px;
  border-radius: inherit;
  outline-offset: -3px;
}
.scheme-sample {
  justify-content: center;
  height: 42px;
  font-size: 14px;
  border: 1px solid;
  border-radius: 6px;
  gap: 9px;
}
.scheme-sample span:first-child {
  padding: 3px 5px;
  border-radius: 4px;
}
.scheme-sample small {
  font-size: 11px;
  margin-right: 2px;
}
.scheme-label {
  color: var(--ink-800);
  padding-left: 2px;
  padding-right: 23px;
  line-height: 20px;
  font-size: 12px;
}
.scheme:has(.scheme-tools-mini > button + button) .scheme-label {
  padding-right: 46px;
}
.scheme-label .el-icon {
  vertical-align: -1px;
  margin-right: 3px;
}
.scheme-tools-mini {
  position: absolute;
  bottom: 5px;
  right: 5px;
  gap: 0;
}
.scheme-tools-mini button {
  font-size: 13px;
  width: 23px;
}
.empty-schemes {
  grid-column: 1 / -1;
  justify-content: center;
  min-height: 148px;
  color: var(--ink-500);
}
.inspector-content {
  font-size: 13px;
  color: var(--ink-800);
}
.font-line {
  margin-bottom: 12px;
}
.font-line > span {
  flex: 0 0 64px;
}
.font-line .el-select {
  min-width: 0;
}
.dimensions-grid {
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 15px 12px;
  padding-top: 15px;
  border-top: 1px solid var(--color-line-soft);
}
.dimension {
  display: grid;
  gap: 6px;
}
.dimension .el-input-number {
  width: 100%;
}
.dimension small {
  font-size: 11px;
}
.copy-note {
  justify-content: space-between;
  margin-bottom: 14px;
}
.palette-field {
  border-bottom: 1px solid var(--color-line-soft);
  padding: 9px 0;
}
.palette-field code {
  display: block;
  color: var(--ink-500);
  font-size: 11px;
  margin-top: 4px;
}
.scope-help {
  line-height: 1.75;
}
.scope-help p {
  margin: 5px 0 16px;
  color: var(--ink-600);
}
.scope-help code {
  display: block;
  padding: 8px 10px;
  margin: 8px 0 16px;
  background: var(--brand-50);
  border-radius: 6px;
  overflow-wrap: anywhere;
  user-select: text;
}
/* Vertical candidates need height. Place controls alongside the sample
   instead of shrinking the entire line to fit a horizontal strip. */
@container (min-width: 701px) {
  .preview-pane.vertical {
    display: grid;
    grid-template-columns: minmax(158px, 1fr) minmax(182px, 0.95fr);
    grid-template-rows: auto minmax(0, 1fr);
  }
  .vertical .preview-head {
    grid-column: 1/-1;
  }
  .vertical .layout-controls {
    padding: var(--air);
    overflow-y: auto;
    border-inline-start: 1px solid var(--color-line-soft);
    scrollbar-width: thin;
    align-content: center;
  }
  .vertical .dimension-title {
    display: grid;
    gap: 3px;
    border: none;
    padding-top: 0;
  }
  .vertical .dimension-title span {
    font-size: 11px;
  }
  .vertical .sizes,
  .vertical .orientation {
    grid-template-columns: 1fr;
    gap: 7px;
  }
  .vertical .sizes button {
    justify-content: space-between;
    padding: 7px 12px;
  }
  .vertical .orientation span {
    margin-bottom: 4px;
  }
  .vertical .sample-preview {
    min-height: 0;
  }
}
@container (max-width: 865px) {
  .inspector-tabs button .el-icon {
    display: none;
  }
  .scheme-grid {
    gap: 8px;
    padding-inline: 10px;
  }
  .dimension-title span {
    font-size: 11px;
  }
  .scheme-sample {
    gap: 6px;
  }
  .sizes {
    gap: 7px;
  }
}
@container (max-width: 700px) {
  .appearance-split {
    grid-template-columns: 1fr;
    flex: none;
    max-height: none;
  }
  .preview-pane.vertical .sample-preview {
    --preview-height: 280px;
  }
  .preview-pane .sample-preview {
    --preview-height: 170px;
  }
  .theme-inspector {
    max-height: 540px;
  }
}
@media (max-height: 680px) {
  .layout-controls {
    padding-bottom: 10px;
  }
  .orientation {
    margin-top: 10px;
  }
  .dimension-title {
    padding: 9px 0;
  }
  .sizes button {
    padding: 7px 4px;
  }
}
</style>
