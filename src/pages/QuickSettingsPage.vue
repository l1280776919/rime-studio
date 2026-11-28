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
import { api } from "../api";
import { useRoute, useRouter } from "vue-router";
import {
  quickSettingsCatalog,
  settingGroups,
  filterQuickSettings,
  editableQuickSettings,
  type SettingGroup,
} from "../settings/quickSettingsCatalog";
import SettingsSaveBar from "../components/common/SettingsSaveBar.vue";
import { useSaveShortcut } from "../composables/useSaveShortcut";
import { useSettingsDocument } from "../composables/useSettingsDocument";
import { confirmSchemaDeployment } from "../composables/confirmSchemaDeployment";
import { useConfigReload } from "../composables/useConfigReload";
import { useStudioStore } from "../stores/studio";
import { useErrorHandler } from "../composables/useErrorHandler";
import { Connection, FirstAidKit, View } from "@element-plus/icons-vue";
import type {
  ConfigHealthCheck,
  ConfigHealthReport,
  ConfigPreview,
  QuickSettingsConfig,
  RimeEnvironment,
  RimeIceSettings,
  SchemaInfo,
} from "../types";
import DoublePinyinVisualizer from "../components/schemas/DoublePinyinVisualizer.vue";
import LuaPluginManager from "../components/plugins/LuaPluginManager.vue";

const props = defineProps<{
  env?: RimeEnvironment;
  installingRecipe?: string;
}>();

const emit = defineEmits<{
  saved: [];
  deploy: [];
  install: [recipe: string];
}>();

const saving = ref(false);
const deploying = ref(false);
const checkingHealth = ref(false);
const repairingHealth = ref(false);
const repairingHealthItem = ref<string>();
const postDeployChecking = ref(false);
const previewing = ref(false);
const showPreviewDialog = ref(false);
const showHealthDialog = ref(false);
const schemas = ref<SchemaInfo[]>([]);
const healthReport = ref<ConfigHealthReport>();
const configPreview = ref<ConfigPreview>();
let disposed = false;
let postDeployTimer: ReturnType<typeof setTimeout> | undefined;

const { withErrorHandling } = useErrorHandler();

const form = reactive<QuickSettingsConfig>({
  schema_id: "",
  page_size: 7,
  switch_key: "shift",
  paging_keys: "comma_period",
  navigation_keys: "up_down",
  horizontal: true,
  inline_preedit: true,
});

const iceSettings = reactive<RimeIceSettings>({
  emoji: true,
  traditionalization: false,
  ascii_punct: false,
  full_shape: false,
  search_single_char: false,
  fuzzy_pinyin: false,
  traditional_preset: "s2t.json",
  fuzzy_pairs: [],
  typo_correction: false,
  typo_rules: [],
});

interface FuzzyGroup {
  name: string;
  pairs: { key: string; label: string; desc: string }[];
}

const fuzzyGroups: FuzzyGroup[] = [
  {
    name: "平翘舌音",
    pairs: [
      { key: "z_zh", label: "z ⇄ zh", desc: "例如：早 / 找" },
      { key: "c_ch", label: "c ⇄ ch", desc: "例如：草 / 吵" },
      { key: "s_sh", label: "s ⇄ sh", desc: "例如：三 / 山" },
    ],
  },
  {
    name: "鼻音 / 边音",
    pairs: [
      { key: "l_n", label: "l ⇄ n", desc: "例如：蓝 / 男" },
      { key: "r_l", label: "r ⇄ l", desc: "例如：日 / 力" },
      { key: "f_h", label: "f ⇄ h", desc: "例如：发 / 花" },
    ],
  },
  {
    name: "前后鼻音",
    pairs: [
      { key: "an_ang", label: "an ⇄ ang", desc: "例如：安 / 昂" },
      { key: "en_eng", label: "en ⇄ eng", desc: "例如：森 / 僧" },
      { key: "in_ing", label: "in ⇄ ing", desc: "例如：因 / 英" },
      { key: "ian_iang", label: "ian ⇄ iang", desc: "例如：简 / 讲" },
      { key: "uan_uang", label: "uan ⇄ uang", desc: "例如：关 / 光" },
    ],
  },
  {
    name: "韵母 / 介音容错",
    pairs: [
      { key: "ui_uei", label: "ui ⇄ uei", desc: "例如：归 gui / guei" },
      { key: "un_uen", label: "un ⇄ uen", desc: "例如：论 lun / luen" },
      { key: "iu_iou", label: "iu ⇄ iou", desc: "例如：流 liu / liou" },
    ],
  },
];

const allFuzzyKeys = fuzzyGroups.flatMap((g) => g.pairs.map((p) => p.key));

const typoGroups: FuzzyGroup[] = [
  {
    name: "尾音键位误触",
    pairs: [
      { key: "mg_ng", label: "mg → ng", desc: "例如：zhomg → 中" },
      { key: "gn_ng", label: "gn → ng", desc: "例如：zhogn → 中" },
    ],
  },
  {
    name: "常见拼写颠倒",
    pairs: [
      { key: "ia_swap", label: "ai → ia", desc: "例如：qai → 洽" },
      { key: "an_swap", label: "na → an", desc: "例如：dna → 单" },
      { key: "en_swap", label: "ne → en", desc: "例如：rne → 人" },
      { key: "in_swap", label: "ni → in", desc: "例如：qni → 亲" },
      { key: "un_swap", label: "nu → un", desc: "例如：qnu → 群" },
      { key: "ian_swap", label: "ain → ian", desc: "例如：qain → 前" },
    ],
  },
  {
    name: "复韵母颠倒（易碰撞）",
    pairs: [
      { key: "uai_swap", label: "uia → uai", desc: "例如：huia → 坏" },
      { key: "uan_swap", label: "una → uan", desc: "例如：luna → 乱" },
    ],
  },
];

const allTypoKeys = typoGroups.flatMap((g) => g.pairs.map((p) => p.key));

type AlgebraListKind = "fuzzy" | "typo";

function algebraListState(kind: AlgebraListKind): {
  listKey: "fuzzy_pairs" | "typo_rules";
  flagKey: "fuzzy_pinyin" | "typo_correction";
  allKeys: string[];
  defaultKeys: string[];
} {
  return kind === "fuzzy"
    ? {
        listKey: "fuzzy_pairs",
        flagKey: "fuzzy_pinyin",
        allKeys: allFuzzyKeys,
        defaultKeys: ["z_zh", "c_ch", "s_sh", "an_ang", "en_eng", "in_ing"],
      }
    : {
        listKey: "typo_rules",
        flagKey: "typo_correction",
        allKeys: allTypoKeys,
        defaultKeys: [
          "mg_ng",
          "gn_ng",
          "ia_swap",
          "an_swap",
          "en_swap",
          "in_swap",
          "un_swap",
          "ian_swap",
        ],
      };
}

function isAlgebraItemActive(kind: AlgebraListKind, key: string): boolean {
  const { listKey } = algebraListState(kind);
  return iceSettings[listKey]?.includes(key) ?? false;
}

function toggleAlgebraItem(kind: AlgebraListKind, key: string) {
  const { listKey, flagKey } = algebraListState(kind);
  const current = iceSettings[listKey] ?? [];
  const next = current.includes(key) ? current.filter((item) => item !== key) : [...current, key];
  iceSettings[listKey] = next;
  iceSettings[flagKey] = next.length > 0;
}

function selectAllAlgebraItems(kind: AlgebraListKind) {
  const { listKey, flagKey, allKeys } = algebraListState(kind);
  iceSettings[listKey] = [...allKeys];
  iceSettings[flagKey] = true;
}

function clearAllAlgebraItems(kind: AlgebraListKind) {
  const { listKey, flagKey } = algebraListState(kind);
  iceSettings[listKey] = [];
  iceSettings[flagKey] = false;
}

function onMasterAlgebraToggle(kind: AlgebraListKind, val: boolean | string | number) {
  const { listKey, defaultKeys } = algebraListState(kind);
  if (val) {
    if (!iceSettings[listKey] || iceSettings[listKey]!.length === 0) {
      iceSettings[listKey] = [...defaultKeys];
    }
  } else {
    iceSettings[listKey] = [];
  }
}

const activeSchema = computed(() => {
  return schemas.value.find((schema) => schema.id === form.schema_id);
});
const hasRimeIce = computed(() => {
  return (
    schemas.value.some((schema) => schema.id.includes("rime_ice")) ||
    props.env?.custom_files.some(
      (file) =>
        file.exists &&
        ["rime_ice.schema.yaml", "rime_ice.dict.yaml", "rime_ice.custom.yaml"].includes(file.name),
    )
  );
});

const schemaPresets = [
  { id: "rime_ice", name: "雾凇拼音", description: "雾凇默认全拼方案" },
  { id: "double_pinyin", name: "自然码双拼", description: "常见双拼入口" },
  { id: "double_pinyin_flypy", name: "小鹤双拼", description: "小鹤双拼入口" },
  { id: "luna_pinyin", name: "朙月拼音", description: "Rime 内置拼音方案" },
];

const showKeymap = ref(false);
const isDoublePinyin = computed(
  () =>
    form.schema_id.includes("double_pinyin") ||
    form.schema_id.includes("flypy") ||
    form.schema_id.includes("ziranma"),
);

const mockWords = [
  "我们",
  "文明",
  "蜗牛",
  "握手",
  "卧室",
  "莴苣",
  "沃土",
  "乌鸦",
  "舞会",
  "污染",
  "无聊",
  "物价",
];

const liveCandidates = computed(() => {
  const size = Math.max(3, Math.min(form.page_size || 7, 12));
  const words = mockWords.slice(0, size);
  if (iceSettings.emoji && words.length > 0) {
    return ["我们 😊", ...words.slice(1)];
  }
  return words;
});

function applyConfig(config: QuickSettingsConfig) {
  Object.assign(form, config);
}

function schedulePostDeployCheck() {
  if (postDeployTimer) {
    clearTimeout(postDeployTimer);
  }
  postDeployChecking.value = true;
  postDeployTimer = setTimeout(async () => {
    const report = await withErrorHandling(() => api.inspectConfigHealth());
    if (disposed) return;
    if (report) {
      healthReport.value = report;
      const hasError = report.checks.some((check) => check.status === "error");
      const hasWarning = report.checks.some((check) => check.status === "warning");
      if (hasError) {
        ElMessage.warning("部署后复检仍有阻断项");
      } else if (hasWarning) {
        ElMessage.warning("部署后复检完成，还有提醒项");
      } else {
        ElMessage.success("部署后复检通过");
      }
    }
    postDeployChecking.value = false;
    postDeployTimer = undefined;
  }, 3000);
}

const studio = useStudioStore();
const document = useSettingsDocument(
  () => ({ quick: { ...form }, ice: { ...iceSettings } }),
  (value) => {
    applyConfig(value.quick);
    Object.assign(iceSettings, value.ice);
  },
  () =>
    withErrorHandling(async () => {
      const [quick, schemaList, report, ice] = await Promise.all([
        api.getQuickSettings(),
        api.listSchemas(),
        api.inspectConfigHealth(),
        api.getRimeIceSettings(),
      ]);
      schemas.value = schemaList;
      healthReport.value = report;
      return { quick: editableQuickSettings(quick), ice };
    }),
  (value) =>
    withErrorHandling(async () => {
      // Validate all participating files before any write; disk failures still have backups.
      await Promise.all([
        api.previewQuickSettings(value.quick),
        hasRimeIce.value ? api.previewRimeIceSettings(value.ice) : Promise.resolve(null),
      ]);
      const quick = await api.saveQuickSettings(value.quick);
      const ice = hasRimeIce.value ? await api.saveRimeIceSettings(value.ice) : value.ice;
      return { quick: editableQuickSettings(quick), ice };
    }),
);
const { loading, ready, dirty } = document;
const settingsActive = ref(false);
const settingsGroup = ref<SettingGroup>("all");
const showCandidatePreview = ref(false);
const pageRoot = ref<HTMLDivElement>();
const route = useRoute();
const router = useRouter();
const availableSettings = computed(() =>
  quickSettingsCatalog.filter((item) => item.group !== "ice" || hasRimeIce.value),
);
const matchedSettings = computed(() =>
  filterQuickSettings(availableSettings.value, settingsGroup.value),
);
function settingVisible(id: string) {
  return matchedSettings.value.some((item) => item.id === id);
}
function groupVisible(group: SettingGroup) {
  return matchedSettings.value.some((item) => item.group === group);
}
watch(
  () => [route.name, route.query.setting, ready.value, loading.value, settingsActive.value],
  async () => {
    if (!settingsActive.value || route.name !== "quick" || !ready.value || loading.value) return;
    const item = quickSettingsCatalog.find((item) => item.id === route.query.setting);
    if (!item) return;
    // 外部定位直接打开所属分类，保留跳转到具体设置的能力。
    settingsGroup.value = item.group;
    await nextTick();
    if (!settingsActive.value || route.name !== "quick" || route.query.setting !== item.id) return;
    const element = pageRoot.value?.querySelector<HTMLDivElement>(`[data-setting="${item.id}"]`);
    element?.scrollIntoView({ block: "center", behavior: "smooth" });
    element?.focus({ preventScroll: true });
    const query = { ...route.query };
    delete query.setting;
    if (route.name === "quick" && route.query.setting === item.id) await router.replace({ query });
  },
  { immediate: true },
);
const loadQuickSettings = document.load;
useConfigReload(() => props.env, loadQuickSettings);
onActivated(() => {
  settingsActive.value = true;
});
onDeactivated(() => {
  settingsActive.value = false;
});
watch(
  () => studio.deploying,
  (busy, wasBusy) => {
    if (wasBusy && !busy && studio.lastDeploy?.success) schedulePostDeployCheck();
  },
);

async function saveQuickSettings(shouldDeploy = false) {
  if (studio.mutationBusy) return;
  if (
    !ready.value ||
    loading.value ||
    document.saving.value ||
    repairingHealth.value ||
    repairingHealthItem.value
  )
    return;
  if (ready.value && !loading.value && !document.saving.value && !dirty.value) {
    if (shouldDeploy) emit("deploy");
    return;
  }
  saving.value = !shouldDeploy;
  deploying.value = shouldDeploy;
  // 保存会更新基线，必须提前记录方案是否变化；未保存的草稿不触发部署。
  const schemaChanged = document.isChanged("quick.schema_id");
  try {
    if (await document.save()) {
      emit("saved");
      if (shouldDeploy) {
        ElMessage.success("快速设置已保存，开始部署");
        emit("deploy");
      } else if (schemaChanged) {
        if (await confirmSchemaDeployment(studio.hasDeployer)) emit("deploy");
      } else {
        ElMessage.success("快速设置已保存");
      }
    }
  } finally {
    saving.value = false;
    deploying.value = false;
  }
}

async function previewQuickSettings() {
  if (!ready.value || loading.value || document.saving.value || previewing.value) return;
  previewing.value = true;
  const results = await withErrorHandling(() =>
    Promise.all([
      api.previewQuickSettings({ ...form }),
      hasRimeIce.value ? api.previewRimeIceSettings({ ...iceSettings }) : Promise.resolve(null),
    ]),
  );
  if (results) {
    const [preview, icePreview] = results;
    const combinedFiles = [...(preview?.files ?? []), ...(icePreview?.files ?? [])];
    configPreview.value = { files: combinedFiles };
    showPreviewDialog.value = true;
  }
  previewing.value = false;
}

async function inspectHealth() {
  checkingHealth.value = true;
  const report = await withErrorHandling(() => api.inspectConfigHealth());
  if (report) {
    healthReport.value = report;
    showHealthDialog.value = true;
    const hasError = report.checks.some((check) => check.status === "error");
    if (hasError) {
      ElMessage.warning("发现配置阻断项，建议一键修复");
    } else {
      ElMessage.success("配置体检完成，各项正常");
    }
  }
  checkingHealth.value = false;
}

async function repairHealth() {
  if (repairingHealth.value || repairingHealthItem.value || document.saving.value) return;
  repairingHealth.value = true;
  const report = await withErrorHandling(() => api.repairConfigHealth());
  if (report) {
    healthReport.value = report;
    emit("saved");
    ElMessage.success("已重写干净配置并启动部署");
    schedulePostDeployCheck();
  }
  repairingHealth.value = false;
}

async function repairHealthItem(check: ConfigHealthCheck) {
  if (repairingHealth.value || repairingHealthItem.value || document.saving.value) return;
  repairingHealthItem.value = check.name;
  const report = await withErrorHandling(() => api.repairConfigHealthItem(check.name));
  if (report) {
    healthReport.value = report;
    emit("saved");
    if (check.name === "主题合并" || check.name === "候选数量合并") {
      schedulePostDeployCheck();
    }
    ElMessage.success(`已修复 ${check.name}`);
  }
  repairingHealthItem.value = undefined;
}

function chooseSchema(id: string) {
  form.schema_id = id;
}

function diffLineClass(line: string) {
  if (line.startsWith("+ ")) return "added";
  if (line.startsWith("- ")) return "removed";
  return "";
}

onMounted(loadQuickSettings);

onBeforeUnmount(() => {
  disposed = true;
  document.dispose();
  if (postDeployTimer) {
    clearTimeout(postDeployTimer);
  }
});

async function resetChanges() {
  if (!dirty.value || loading.value || document.saving.value || studio.mutationBusy) return;
  try {
    await ElMessageBox.confirm(
      "将撤销本页尚未保存的修改，恢复到上次读取或保存的内容。",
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
  document.reset();
}

useSaveShortcut(() => saveQuickSettings(false));
</script>

<template>
  <div ref="pageRoot" v-loading="loading" class="quick-settings-workbench">
    <div class="quick-topbar">
      <div class="settings-group-tabs" role="group" aria-label="设置分类">
        <button
          v-for="group in settingGroups"
          :key="group.value"
          type="button"
          :aria-pressed="settingsGroup === group.value"
          :class="{ active: settingsGroup === group.value }"
          @click="settingsGroup = group.value"
        >
          {{ group.label }}
        </button>
      </div>
      <el-dropdown trigger="click">
        <el-button text size="small">更多工具</el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item :icon="FirstAidKit" :disabled="checkingHealth" @click="inspectHealth"
              >配置体检</el-dropdown-item
            >
            <el-dropdown-item :icon="View" :disabled="previewing" @click="previewQuickSettings"
              >查看配置变更</el-dropdown-item
            >
            <el-dropdown-item
              v-if="!hasRimeIce"
              :icon="Connection"
              :disabled="Boolean(installingRecipe)"
              @click="emit('install', 'iDvel/rime-ice:others/recipes/full')"
              >安装雾凇拼音</el-dropdown-item
            >
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>
    <el-empty
      v-if="!matchedSettings.length"
      description="雾凇功能需要先安装雾凇拼音。"
      :image-size="64"
    />

    <!-- Active Schema Chooser -->
    <div
      v-show="groupVisible('schema')"
      data-setting="schema_id"
      role="group"
      aria-label="输入方案"
      tabindex="-1"
      class="setting-card"
    >
      <div class="setting-card-header">
        <span class="setting-card-title">输入方案</span>
        <span class="panel-caption">{{
          activeSchema?.name || form.schema_id || "选择已安装的方案"
        }}</span>
      </div>

      <div class="schema-settings-body">
        <div
          v-if="settingsGroup === 'schema' || settingsGroup === 'all'"
          class="schema-choice-grid"
        >
          <button
            v-for="preset in schemaPresets"
            :key="preset.id"
            type="button"
            class="schema-choice-btn"
            :class="{ active: form.schema_id === preset.id }"
            :aria-pressed="form.schema_id === preset.id"
            :disabled="!schemas.some((schema) => schema.id === preset.id)"
            :title="
              schemas.some((schema) => schema.id === preset.id)
                ? preset.description
                : '此方案尚未安装，请到方案管理中安装'
            "
            @click="chooseSchema(preset.id)"
          >
            <strong>{{ preset.name }}</strong>
            <span>{{ preset.description }}</span>
          </button>
        </div>

        <div class="schema-select-row">
          <el-select
            v-model="form.schema_id"
            aria-label="输入方案"
            filterable
            placeholder="选择输入方案"
            size="small"
            style="flex: 1"
            :loading="loading"
          >
            <el-option
              v-for="schema in schemas"
              :key="schema.id"
              :label="`${schema.name} (${schema.id})`"
              :value="schema.id"
            />
          </el-select>

          <el-button
            v-if="isDoublePinyin || showKeymap"
            size="small"
            type="primary"
            plain
            @click="showKeymap = !showKeymap"
          >
            {{ showKeymap ? "收起键位图" : "查看双拼键位图" }}
          </el-button>
        </div>

        <div v-if="showKeymap" style="margin-top: 14px">
          <DoublePinyinVisualizer />
        </div>
      </div>
    </div>

    <!-- Interactive Live Candidate Window Simulation Sandbox -->
    <section v-show="groupVisible('display')" class="live-sandbox-stage panel">
      <div class="sandbox-stage-bar">
        <strong>候选显示</strong>
        <el-button
          link
          :aria-expanded="showCandidatePreview"
          @click="showCandidatePreview = !showCandidatePreview"
        >
          {{ showCandidatePreview ? "收起预览" : "查看效果" }}
        </el-button>
      </div>

      <!-- Preview Canvas -->
      <div v-if="showCandidatePreview" class="sandbox-canvas">
        <div class="realistic-weasel-window">
          <!-- Non-inline Preedit -->
          <div v-if="!form.inline_preedit" class="weasel-box-preedit">
            <span>wo'men</span>
          </div>

          <!-- Candidates -->
          <div class="weasel-box-candidates" :class="{ vertical: !form.horizontal }">
            <span
              v-for="(word, idx) in liveCandidates"
              :key="word"
              class="candidate-pill"
              :class="{ active: idx === 0 }"
            >
              <em class="cand-idx">{{ idx + 1 }}.</em> {{ word }}
            </span>
          </div>
        </div>
      </div>

      <!-- Quick Knobs Bar -->
      <div class="stage-knobs">
        <div
          v-show="settingVisible('page_size')"
          data-setting="page_size"
          role="group"
          aria-label="候选词数"
          tabindex="-1"
          class="knob-item"
        >
          <span class="knob-label">候选词数 ({{ form.page_size }})</span>
          <el-slider
            v-model="form.page_size"
            aria-label="候选词数"
            :min="3"
            :max="12"
            size="small"
            style="width: 140px"
          />
        </div>

        <div
          v-show="settingVisible('horizontal')"
          data-setting="horizontal"
          role="group"
          aria-label="排布方向"
          tabindex="-1"
          class="knob-item"
        >
          <span class="knob-label">排布方向</span>
          <el-segmented
            v-model="form.horizontal"
            aria-label="排布方向"
            size="small"
            :options="[
              { label: '横排', value: true },
              { label: '竖排', value: false },
            ]"
          />
        </div>

        <div
          v-show="settingVisible('inline_preedit')"
          data-setting="inline_preedit"
          role="group"
          aria-label="拼音编码位置"
          tabindex="-1"
          class="knob-item"
        >
          <span class="knob-label">拼音编码</span>
          <el-segmented
            v-model="form.inline_preedit"
            aria-label="拼音编码位置"
            size="small"
            :options="[
              { label: '行内跟随', value: true },
              { label: '窗顶独立', value: false },
            ]"
          />
        </div>
      </div>
    </section>

    <!-- Scheme & Layout Settings (Grouped) -->
    <div v-show="groupVisible('keys')" class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">按键习惯</span>
      </div>

      <div class="setting-group compact-settings-grid">
        <div
          v-show="settingVisible('switch_key')"
          data-setting="switch_key"
          role="group"
          aria-label="Shift 按键行为"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">Shift 按键行为</span>
          </div>
          <div class="setting-control" style="width: 220px">
            <el-select v-model="form.switch_key" aria-label="Shift 按键行为" size="small">
              <el-option label="提交编码并切换中英" value="shift" />
              <el-option label="不处理 Shift" value="none" />
            </el-select>
          </div>
        </div>

        <div
          v-show="settingVisible('paging_keys')"
          data-setting="paging_keys"
          role="group"
          aria-label="翻页按键"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">翻页按键</span>
          </div>
          <div class="setting-control" style="width: 220px">
            <el-select v-model="form.paging_keys" aria-label="翻页按键" size="small">
              <el-option label="逗号 / 句号 (, .)" value="comma_period" />
              <el-option label="减号 / 等号 (- =)" value="minus_equal" />
              <el-option label="方向键上下 (↑ ↓)" value="arrow_keys" />
            </el-select>
          </div>
        </div>

        <div
          v-show="settingVisible('navigation_keys')"
          data-setting="navigation_keys"
          role="group"
          aria-label="候选选择键"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">候选选择键</span>
          </div>
          <div class="setting-control" style="width: 220px">
            <el-select v-model="form.navigation_keys" aria-label="候选选择键" size="small">
              <el-option label="方向键上下 (↑ ↓)" value="up_down" />
              <el-option label="方向键左右 (← →)" value="left_right" />
            </el-select>
          </div>
        </div>
      </div>
    </div>

    <!-- Rime Ice Preferences (Flat Rows) -->
    <div v-if="hasRimeIce" v-show="groupVisible('ice')" class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">输入偏好</span>
      </div>

      <div class="ice-list-grid">
        <div
          v-show="settingVisible('emoji')"
          data-setting="emoji"
          role="group"
          aria-label="Emoji 表情联想"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">Emoji 表情联想</span>
          </div>
          <el-switch v-model="iceSettings.emoji" aria-label="Emoji 表情联想" />
        </div>

        <div
          v-show="settingVisible('traditionalization')"
          data-setting="traditionalization"
          role="group"
          aria-label="简繁转换"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">简繁转换输出</span>
          </div>
          <div class="ice-tile-controls">
            <el-select
              v-if="iceSettings.traditionalization"
              v-model="iceSettings.traditional_preset"
              aria-label="繁体转换地区"
              size="small"
              style="width: 120px"
            >
              <el-option label="通用繁体" value="s2t.json" />
              <el-option label="台湾繁体" value="s2tw.json" />
              <el-option label="香港繁体" value="s2hk.json" />
            </el-select>
            <el-switch v-model="iceSettings.traditionalization" aria-label="简繁转换" />
          </div>
        </div>

        <div
          v-show="settingVisible('ascii_punct')"
          data-setting="ascii_punct"
          role="group"
          aria-label="英文半角标点"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">英文半角标点</span>
          </div>
          <el-switch v-model="iceSettings.ascii_punct" aria-label="英文半角标点" />
        </div>

        <div
          v-show="settingVisible('full_shape')"
          data-setting="full_shape"
          role="group"
          aria-label="全角字符"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">全角字符</span>
          </div>
          <el-switch v-model="iceSettings.full_shape" aria-label="全角字符" />
        </div>

        <div
          v-show="settingVisible('search_single_char')"
          data-setting="search_single_char"
          role="group"
          aria-label="辅码单字优先"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">辅码单字优先</span>
          </div>
          <el-switch v-model="iceSettings.search_single_char" aria-label="辅码单字优先" />
        </div>

        <div
          v-show="settingVisible('fuzzy_pinyin')"
          data-setting="fuzzy_pinyin"
          role="group"
          aria-label="模糊音纠错"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">模糊音</span>
          </div>
          <el-switch
            v-model="iceSettings.fuzzy_pinyin"
            aria-label="模糊音纠错"
            @change="onMasterAlgebraToggle('fuzzy', $event)"
          />
        </div>

        <div
          v-if="iceSettings.fuzzy_pinyin"
          v-show="settingVisible('fuzzy_pinyin')"
          class="fuzzy-pairs-card inline-subpanel"
        >
          <div class="fuzzy-pairs-toolbar">
            <span class="fuzzy-toolbar-title">
              容错发音 ({{ iceSettings.fuzzy_pairs?.length ?? 0 }})
            </span>
            <div class="fuzzy-toolbar-actions">
              <el-button link type="primary" size="small" @click="selectAllAlgebraItems('fuzzy')">
                全选
              </el-button>
              <el-button link type="info" size="small" @click="clearAllAlgebraItems('fuzzy')">
                清空
              </el-button>
            </div>
          </div>

          <div class="fuzzy-groups-wrap">
            <div v-for="group in fuzzyGroups" :key="group.name" class="fuzzy-group-col">
              <span class="fuzzy-group-title">{{ group.name }}</span>
              <div class="fuzzy-chips-row">
                <button
                  v-for="pair in group.pairs"
                  :key="pair.key"
                  type="button"
                  class="fuzzy-chip-btn"
                  :class="{ active: isAlgebraItemActive('fuzzy', pair.key) }"
                  :title="pair.desc"
                  @click="toggleAlgebraItem('fuzzy', pair.key)"
                >
                  <span class="chip-label">{{ pair.label }}</span>
                  <small class="chip-desc">{{ pair.desc.replace("例如：", "") }}</small>
                </button>
              </div>
            </div>
          </div>
        </div>

        <div
          v-show="settingVisible('typo_correction')"
          data-setting="typo_correction"
          role="group"
          aria-label="拼音纠错"
          tabindex="-1"
          class="setting-row"
        >
          <div class="setting-lead">
            <span class="setting-label">拼音纠错</span>
          </div>
          <el-switch
            v-model="iceSettings.typo_correction"
            aria-label="拼音纠错"
            @change="onMasterAlgebraToggle('typo', $event)"
          />
        </div>

        <div
          v-if="iceSettings.typo_correction"
          v-show="settingVisible('typo_correction')"
          class="fuzzy-pairs-card inline-subpanel"
        >
          <div class="fuzzy-pairs-toolbar">
            <span class="fuzzy-toolbar-title">
              纠错规则 ({{ iceSettings.typo_rules?.length ?? 0 }})
            </span>
            <div class="fuzzy-toolbar-actions">
              <el-button link type="primary" size="small" @click="selectAllAlgebraItems('typo')">
                全选
              </el-button>
              <el-button link type="info" size="small" @click="clearAllAlgebraItems('typo')">
                清空
              </el-button>
            </div>
          </div>

          <div class="fuzzy-groups-wrap">
            <div v-for="group in typoGroups" :key="group.name" class="fuzzy-group-col">
              <span class="fuzzy-group-title">{{ group.name }}</span>
              <div class="fuzzy-chips-row">
                <button
                  v-for="rule in group.pairs"
                  :key="rule.key"
                  type="button"
                  class="fuzzy-chip-btn"
                  :class="{ active: isAlgebraItemActive('typo', rule.key) }"
                  :title="rule.desc"
                  @click="toggleAlgebraItem('typo', rule.key)"
                >
                  <span class="chip-label">{{ rule.label }}</span>
                  <small class="chip-desc">{{ rule.desc.replace("例如：", "") }}</small>
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Lua Plugins -->
    <details
      v-show="settingVisible('lua')"
      data-setting="lua"
      tabindex="-1"
      class="settings-extensions"
      :open="settingsGroup === 'extensions'"
    >
      <summary>Lua 扩展</summary>
      <LuaPluginManager @change="emit('saved')" @deploy="emit('deploy')" />
    </details>

    <SettingsSaveBar
      class="quick-save-bar"
      :ready="ready"
      :dirty="dirty"
      :loading="loading"
      :saving="document.saving.value"
      :deploying="studio.deploying"
      :busy="studio.mutationBusy || repairingHealth || Boolean(repairingHealthItem)"
      :has-deployer="studio.hasDeployer"
      @save="saveQuickSettings(false)"
      @deploy="saveQuickSettings(true)"
      @reset="resetChanges"
      @retry="loadQuickSettings"
    />

    <!-- Health Dialog -->
    <el-dialog
      v-model="showHealthDialog"
      title="Rime 配置健康体检报告"
      width="650px"
      append-to-body
    >
      <div v-if="healthReport" class="health-dialog-body">
        <div class="health-summary-banner">
          <span>共执行 {{ healthReport.checks.length }} 项配置兼容性检查</span>
          <el-button type="warning" size="small" :loading="repairingHealth" @click="repairHealth">
            一键修复全部
          </el-button>
        </div>

        <div class="health-checks-list">
          <div
            v-for="check in healthReport.checks"
            :key="check.name"
            class="check-row"
            :class="`status-${check.status}`"
          >
            <div class="check-left">
              <el-tag
                size="small"
                :type="
                  check.status === 'ok'
                    ? 'success'
                    : check.status === 'warning'
                      ? 'warning'
                      : 'danger'
                "
                effect="light"
              >
                {{ check.status === "ok" ? "正常" : check.status === "warning" ? "提醒" : "错误" }}
              </el-tag>
              <strong>{{ check.name }}</strong>
              <span class="check-message">{{ check.detail }}</span>
            </div>

            <el-button
              v-if="check.status !== 'ok'"
              size="small"
              type="primary"
              plain
              :loading="repairingHealthItem === check.name"
              @click="repairHealthItem(check)"
            >
              修复
            </el-button>
          </div>
        </div>
      </div>
    </el-dialog>

    <!-- Diff Dialog -->
    <el-dialog
      v-model="showPreviewDialog"
      title="快速设置配置变更预览"
      width="760px"
      append-to-body
    >
      <p class="helper-text" style="margin-top: 0">
        确认将写入配置文件的 patch 差异，未知手写键始终安全保留。
      </p>
      <div v-if="configPreview?.files.some((f) => f.changed)" class="config-preview-list">
        <section
          v-for="file in configPreview.files"
          :key="file.name"
          class="config-preview-file"
          :class="{ unchanged: !file.changed }"
        >
          <header>
            <strong>{{ file.name }}</strong>
            <el-tag :type="file.changed ? 'warning' : 'success'" size="small" effect="light">
              {{ file.changed ? "将更新" : "无变化" }}
            </el-tag>
          </header>
          <pre v-if="file.changed"><span
            v-for="(line, idx) in file.diff_lines"
            :key="idx"
            :class="diffLineClass(line)"
          >{{ line }}</span></pre>
        </section>
      </div>
      <el-empty v-else description="没有检测到配置变更" :image-size="64" />
    </el-dialog>
  </div>
</template>

<style scoped>
.quick-settings-workbench {
  display: flex;
  flex-direction: column;
  gap: 20px;
  max-width: 1040px;
  margin: 0 auto;
}

/* Sandbox Stage */
.live-sandbox-stage {
  padding: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.sandbox-stage-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 16px;
  background: var(--color-surface-soft);
  border-bottom: 1px solid var(--color-line-soft);
}

.stage-title-wrap {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--ink-900);
}

.stage-chips {
  display: flex;
  gap: 6px;
}

.chip-item {
  font-size: 10px;
  font-weight: 700;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  padding: 2px 8px;
  border-radius: var(--radius-full);
  color: var(--ink-600);
}

.sandbox-canvas {
  min-height: 120px;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px 20px;
  background: linear-gradient(135deg, #f8fafc 0%, #e2e8f0 100%);
}

html[data-theme="dark"] .sandbox-canvas {
  background: linear-gradient(135deg, #0f172a 0%, #1e293b 100%);
}

.realistic-weasel-window {
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-md);
  padding: 8px 12px;
  box-shadow: 0 16px 36px -8px rgba(0, 0, 0, 0.25);
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.weasel-box-preedit {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-600);
  border-bottom: 1px solid var(--color-line-soft);
  padding-bottom: 4px;
  margin-bottom: 2px;
}

.weasel-box-candidates {
  display: flex;
  gap: 8px;
  white-space: nowrap;
}

.weasel-box-candidates.vertical {
  flex-direction: column;
}

.candidate-pill {
  font-size: 13px;
  padding: 2px 6px;
  border-radius: 4px;
  color: var(--ink-800);
}

.candidate-pill.active {
  background: var(--brand-600);
  color: #fff;
  font-weight: 700;
}

.cand-idx {
  font-style: normal;
  font-size: 0.85em;
  opacity: 0.8;
}

.stage-knobs {
  display: flex;
  align-items: center;
  padding: 12px 18px;
  background: var(--color-surface);
  border-top: 1px solid var(--color-line-soft);
  gap: 16px 20px;
  flex-wrap: wrap;
}

.knob-item {
  display: flex;
  align-items: center;
  gap: 10px;
  white-space: nowrap;
}

.knob-label {
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-600);
}

.knob-divider {
  width: 1px;
  height: 20px;
  background: var(--color-line-soft);
}

@media (max-width: 768px) {
  .knob-divider {
    display: none;
  }
}

/* Schema Presets Grid */
.schema-choice-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 10px;
}

.schema-choice-btn {
  display: flex;
  flex-direction: column;
  padding: 10px 12px;
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-sm);
  cursor: pointer;
  text-align: left;
  transition: all var(--transition-fast);
}

.schema-choice-btn:hover {
  background: var(--color-surface-hover);
  border-color: var(--brand-300);
}
.schema-choice-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.schema-choice-btn:disabled:hover {
  transform: none;
  border-color: var(--color-line);
  box-shadow: none;
}

.schema-choice-btn.active {
  background: var(--brand-50, #eff6ff);
  border-color: var(--brand-500);
  box-shadow: 0 0 0 1px var(--brand-500);
}

html[data-theme="dark"] .schema-choice-btn.active {
  background: rgba(37, 99, 235, 0.15);
}

.schema-choice-btn strong {
  font-size: 12px;
  color: var(--ink-900);
}

.schema-choice-btn span {
  font-size: 10px;
  color: var(--color-muted);
}

/* 简单设置按可用宽度并排，搜索只剩一项时也保持紧凑，不拉满整行。 */
.rime-ice-bento-section {
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.bento-section-title {
  margin: 0;
  font-size: 15px;
  font-weight: 800;
  color: var(--ink-900);
}

.bento-section-subtitle {
  margin: 2px 0 0;
  font-size: 12px;
  color: var(--color-muted);
}

.ice-bento-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
  gap: 8px 24px;
}
.ice-tile {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
  padding: 10px 0;
  align-self: start;
  flex-wrap: wrap;
}
.ice-tile > .el-switch {
  flex-shrink: 0;
}
.ice-tile-controls {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.ice-tile-info {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: 1;
  min-width: 160px;
}

.ice-tile-info strong {
  display: block;
  font-size: 13px;
  color: var(--ink-900);
}

.ice-tile-info small {
  display: block;
  font-size: 11px;
  color: var(--color-muted);
  line-height: 1.5;
  margin-top: 3px;
}

/* 下拉选择也复用紧凑栅格：标签和控件在同一小组内，避免横跨整页。 */
.compact-settings-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr));
  gap: 16px 24px;
  padding: 16px 20px;
}
.compact-settings-grid .setting-row {
  flex-direction: column;
  align-items: stretch;
  justify-content: flex-start;
  gap: 10px;
  padding: 0;
  min-width: 0;
  border: 0;
}
.compact-settings-grid .setting-row:hover {
  background: transparent;
}
.compact-settings-grid .setting-control {
  width: 100% !important;
}

/* Fuzzy Pairs Card */
.fuzzy-pairs-card {
  margin-top: 10px;
  padding: 14px;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-sm);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.fuzzy-pairs-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.fuzzy-toolbar-title {
  font-size: 12px;
  font-weight: 750;
  color: var(--ink-800);
}

.fuzzy-groups-wrap {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 12px;
}

.fuzzy-group-col {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.fuzzy-group-title {
  font-size: 11px;
  font-weight: 700;
  color: var(--ink-500);
}

.fuzzy-chips-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.fuzzy-chip-btn {
  display: inline-flex;
  flex-direction: column;
  align-items: flex-start;
  padding: 4px 8px;
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-xs);
  cursor: pointer;
  transition: all var(--transition-fast);
}

.fuzzy-chip-btn:hover {
  border-color: var(--brand-300);
}

.fuzzy-chip-btn.active {
  background: var(--brand-50, #eff6ff);
  border-color: var(--brand-500);
  color: var(--brand-700);
}

html[data-theme="dark"] .fuzzy-chip-btn.active {
  background: rgba(37, 99, 235, 0.2);
  color: var(--brand-300);
}

.chip-label {
  font-size: 11px;
  font-weight: 700;
}

.chip-desc {
  font-size: 9px;
  color: var(--color-muted);
}

/* Health Dialog */
.health-summary-banner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 14px;
  background: var(--color-surface-soft);
  border-radius: var(--radius-sm);
  margin-bottom: 12px;
  font-size: 12px;
}

.health-checks-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.check-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 12px;
  background: var(--color-surface);
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-xs);
}

.check-left {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
}

.check-message {
  color: var(--color-muted);
  font-size: 11px;
}
</style>

<style scoped>
.settings-group-tabs {
  display: flex;
  gap: 4px;
  flex-wrap: wrap;
  border-bottom: 1px solid var(--color-line);
}
.settings-group-tabs button {
  padding: 11px 14px;
  border: 0;
  border-bottom: 2px solid transparent;
  border-radius: 0;
  background: transparent;
  color: var(--color-muted);
  font-size: 13px;
}
.settings-group-tabs button:hover {
  color: var(--ink-900);
  background: var(--color-surface-soft);
}
.settings-group-tabs {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 2px;
  padding: 3px;
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-full);
}

.settings-group-tabs button {
  padding: 5px 12px;
  border: 0;
  border-radius: var(--radius-full);
  background: transparent;
  color: var(--ink-600);
  font-size: 12px;
  font-weight: 550;
  cursor: pointer;
  transition:
    color var(--transition-fast),
    background var(--transition-fast),
    box-shadow var(--transition-fast);
}

.settings-group-tabs button:hover {
  color: var(--ink-900);
}

.settings-group-tabs button.active {
  background: var(--color-surface);
  color: var(--ink-900);
  font-weight: 650;
  box-shadow: var(--shadow-xs);
}
[data-setting] {
  scroll-margin-top: 120px;
}
[data-setting]:focus-visible,
.settings-group-tabs button:focus-visible {
  outline: 2px solid var(--brand-500);
  outline-offset: 3px;
}
.settings-extensions {
  padding: 16px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-lg);
  background: var(--color-surface);
}
.settings-extensions summary {
  cursor: pointer;
  color: var(--ink-800);
  font-weight: 600;
}
.settings-extensions summary small {
  color: var(--ink-500);
  font-weight: 400;
  margin-left: 10px;
}
.settings-extensions[open] summary {
  margin-bottom: 16px;
}

/* 以任务顺序组织常用设置，减少装饰性容器，把视觉重点留给标签和控件。 */
.quick-page-heading {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 20px;
  padding: 4px 0 8px;
}
.quick-page-heading h2 {
  margin: 0;
  font-size: 24px;
  font-weight: 650;
  color: var(--ink-900);
  letter-spacing: -0.03em;
}
.quick-page-heading p {
  margin: 8px 0 0;
  color: var(--color-muted);
  font-size: 13px;
  line-height: 1.6;
}
.quick-topbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}

.inline-subpanel {
  grid-column: 1 / -1;
  margin: 6px 0 8px;
  background: var(--color-surface-soft);
  border-color: var(--color-line-soft);
}

.ice-list-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
  gap: 4px 24px;
  padding: 12px 18px;
}

.ice-list-grid .setting-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 10px;
  border: 0;
  border-radius: var(--radius-sm);
  transition: background var(--transition-fast);
}

.ice-list-grid .setting-row:hover {
  background: var(--color-surface-soft);
}

.quick-settings-workbench > .setting-card,
.quick-settings-workbench > .panel {
  margin: 0;
  border: 1px solid var(--color-line-soft);
  box-shadow: none;
  border-radius: 12px;
}
.quick-settings-workbench > .setting-card:hover {
  box-shadow: none;
  border-color: var(--color-line-soft);
}
.setting-card-header,
.sandbox-stage-bar {
  background: transparent;
  padding: 14px 20px;
  border-bottom: 1px solid var(--color-line-soft);
}
.sandbox-stage-bar > strong {
  font-size: 13px;
  color: var(--ink-800);
}
.schema-settings-body {
  padding: 14px 20px;
}
.schema-select-row {
  display: flex;
  gap: 12px;
  align-items: center;
  max-width: 560px;
}
.schema-choice-grid + .schema-select-row {
  margin-top: 14px;
}
.stage-knobs {
  padding: 16px 20px;
  border-top: 0;
  gap: 20px 32px;
}
.knob-label {
  font-weight: 500;
}
.quick-save-bar {
  position: static;
  top: auto;
  bottom: 0;
  margin-top: 4px;
  box-shadow: none;
}
/* 只有存在未保存修改时才固定操作栏，浏览设置时不遮挡内容。 */
.quick-save-bar.dirty {
  position: sticky;
  box-shadow: 0 -4px 18px color-mix(in srgb, var(--color-bg) 70%, transparent);
}
.bento-section-title {
  font-size: 13px;
  font-weight: 650;
}
.bento-section-subtitle {
  margin-top: 5px;
}
@media (max-width: 760px) {
  .quick-page-heading {
    align-items: flex-start;
  }
  .quick-page-heading h2 {
    font-size: 20px;
  }
  .settings-group-tabs button {
    padding: 10px;
  }
  .setting-row {
    flex-wrap: wrap;
  }
  .setting-row .setting-control {
    width: 100% !important;
  }
  .ice-tile {
    flex-wrap: wrap;
  }
  .quick-save-bar.dirty {
    position: static;
  }
  .sandbox-canvas {
    overflow-x: auto;
    justify-content: flex-start;
  }
}
</style>
