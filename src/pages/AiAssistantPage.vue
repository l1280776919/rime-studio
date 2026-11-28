<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ElMessage } from "element-plus";
import { api } from "../api";
import { useErrorHandler } from "../composables/useErrorHandler";
import type {
  AiBuiltinStatus,
  AiConnectionStatus,
  AiDownloadProgress,
  AiExtractedPhrase,
  AiHabitRecommendation,
  AiLuaExtensionStatus,
  LocalAiConfig,
} from "../types";

const emit = defineEmits<{
  saved: [];
  deploy: [];
}>();

const { withErrorHandling } = useErrorHandler();

const loading = ref(false);
const saving = ref(false);
const testing = ref(false);
const togglingLua = ref(false);
const activeTool = ref<"phrases" | "habits" | "diagnostic">("phrases");

const aiConfig = ref<LocalAiConfig>({
  enabled: false,
  endpoint: "http://127.0.0.1:11434/v1",
  model: "qwen2.5:0.5b",
  api_key: "",
  bridge_enabled: false,
  bridge_port: 19837,
});

const connectionStatus = ref<AiConnectionStatus>();
const luaStatus = ref<AiLuaExtensionStatus>();
const builtinStatus = ref<AiBuiltinStatus>();
const downloadingEngine = ref(false);
const downloadingModelId = ref<string | null>(null);
const startingBuiltin = ref(false);
const downloadProgress = ref<AiDownloadProgress | null>(null);
let unlistenDownloadProgress: UnlistenFn | undefined;

const phraseInput = ref("");
const extractingPhrases = ref(false);
const extractedPhrases = ref<AiExtractedPhrase[]>([]);
const importingPhrases = ref(false);

const habitInput = ref("");
const analyzingHabits = ref(false);
const habitRecommendation = ref<AiHabitRecommendation>();
const applyingHabits = ref(false);

const diagnosticInput = ref("");
const diagnosing = ref(false);
const diagnosticReply = ref("");

async function loadAll() {
  loading.value = true;
  try {
    const [cfg, lua, builtin] = await Promise.all([
      api.getLocalAiConfig(),
      api.getAiLuaStatus(),
      api.getBuiltinAiStatus(),
    ]);
    if (cfg) aiConfig.value = cfg;
    if (lua) luaStatus.value = lua;
    if (builtin) builtinStatus.value = builtin;
  } finally {
    loading.value = false;
  }
}

async function downloadEngine() {
  downloadingEngine.value = true;
  downloadProgress.value = null;
  try {
    const res = await withErrorHandling(() => api.downloadAiEngine());
    if (res) {
      builtinStatus.value = res;
      ElMessage.success("llama-server 推理引擎已就绪");
    }
  } finally {
    downloadingEngine.value = false;
    downloadProgress.value = null;
  }
}

async function downloadModel(modelId: string) {
  downloadingModelId.value = modelId;
  downloadProgress.value = null;
  try {
    const res = await withErrorHandling(() => api.downloadAiModel(modelId));
    if (res) {
      builtinStatus.value = res;
      ElMessage.success("模型下载完成");
    }
  } finally {
    downloadingModelId.value = null;
    downloadProgress.value = null;
  }
}

async function deleteModel(modelId: string) {
  const res = await withErrorHandling(() => api.deleteAiModel(modelId));
  if (res) {
    builtinStatus.value = res;
    ElMessage.success("已删除本地模型文件");
  }
}

async function startBuiltin(modelId: string) {
  startingBuiltin.value = true;
  try {
    const res = await withErrorHandling(() => api.startBuiltinAiServer(modelId));
    if (res) {
      builtinStatus.value = res;
      aiConfig.value = await api.getLocalAiConfig();
      ElMessage.success("内置模型服务已启动并自动连接");
    }
  } finally {
    startingBuiltin.value = false;
  }
}

async function stopBuiltin() {
  startingBuiltin.value = true;
  try {
    const res = await withErrorHandling(() => api.stopBuiltinAiServer());
    if (res) {
      builtinStatus.value = res;
      ElMessage.info("已停止内置模型服务");
    }
  } finally {
    startingBuiltin.value = false;
  }
}

function downloadPercent(progress: AiDownloadProgress): number {
  if (!progress.total || progress.total <= 0) return 0;
  return Math.min(100, Math.round((progress.downloaded / progress.total) * 100));
}

async function saveConfig() {
  saving.value = true;
  try {
    const saved = await withErrorHandling(() => api.saveLocalAiConfig({ ...aiConfig.value }));
    if (saved) {
      aiConfig.value = saved;
      luaStatus.value = await api.getAiLuaStatus();
      ElMessage.success("本地模型配置已保存");
    }
  } finally {
    saving.value = false;
  }
}

async function testConnection() {
  testing.value = true;
  try {
    const status = await withErrorHandling(() => api.testLocalAiConnection({ ...aiConfig.value }));
    if (status) {
      connectionStatus.value = status;
      if (status.ok) {
        ElMessage.success(`${status.message} (${status.latency_ms}ms)`);
      } else {
        ElMessage.warning(status.message);
      }
    }
  } finally {
    testing.value = false;
  }
}

async function installLuaExtension() {
  togglingLua.value = true;
  try {
    const status = await withErrorHandling(() => api.installAiLuaExtension());
    if (status) {
      luaStatus.value = status;
      emit("saved");
      ElMessage.success("已安装 /fix 与 /ai 扩展，部署后生效");
    }
  } finally {
    togglingLua.value = false;
  }
}

async function uninstallLuaExtension() {
  togglingLua.value = true;
  try {
    const status = await withErrorHandling(() => api.uninstallAiLuaExtension());
    if (status) {
      luaStatus.value = status;
      emit("saved");
      ElMessage.success("已移除 /fix 与 /ai 扩展，部署后生效");
    }
  } finally {
    togglingLua.value = false;
  }
}

async function extractPhrases() {
  extractingPhrases.value = true;
  try {
    const result = await withErrorHandling(() => api.aiExtractPhrases(phraseInput.value));
    if (result) {
      extractedPhrases.value = result;
      if (!result.length) {
        ElMessage.info("未识别出可提取的短语");
      }
    }
  } finally {
    extractingPhrases.value = false;
  }
}

async function importExtractedPhrases() {
  if (!extractedPhrases.value.length) return;
  importingPhrases.value = true;
  try {
    const doc = await api.readPhraseDocument();
    const seen = new Set(doc.entries.map((e) => `${e.code}\t${e.text}`));
    const additions = extractedPhrases.value.filter(
      (item) => !seen.has(`${item.code}\t${item.text}`),
    );
    if (!additions.length) {
      ElMessage.info("提取的短语已存在于 custom_phrase.txt 中");
      return;
    }
    await api.saveCustomPhrases([...doc.entries, ...additions], doc.revision);
    emit("saved");
    ElMessage.success(`已追加 ${additions.length} 条短语到 custom_phrase.txt`);
  } finally {
    importingPhrases.value = false;
  }
}

async function analyzeHabits() {
  analyzingHabits.value = true;
  try {
    const result = await withErrorHandling(() => api.aiAnalyzeHabits(habitInput.value));
    if (result) {
      habitRecommendation.value = result;
    }
  } finally {
    analyzingHabits.value = false;
  }
}

async function applyHabitRecommendation() {
  const rec = habitRecommendation.value;
  if (!rec) return;
  applyingHabits.value = true;
  try {
    const current = await api.getRimeIceSettings();
    const nextFuzzy = Array.from(new Set([...(current.fuzzy_pairs ?? []), ...rec.fuzzy_pairs]));
    const nextTypo = Array.from(new Set([...(current.typo_rules ?? []), ...rec.typo_rules]));
    await api.saveRimeIceSettings({
      ...current,
      fuzzy_pinyin: nextFuzzy.length > 0,
      fuzzy_pairs: nextFuzzy,
      typo_correction: nextTypo.length > 0,
      typo_rules: nextTypo,
    });
    emit("saved");
    ElMessage.success("已合并推荐的模糊音与拼音纠错规则，部署后生效");
  } finally {
    applyingHabits.value = false;
  }
}

async function runDiagnostic() {
  diagnosing.value = true;
  try {
    const reply = await withErrorHandling(() => api.aiExplainDiagnostic(diagnosticInput.value));
    if (reply) {
      diagnosticReply.value = reply;
    }
  } finally {
    diagnosing.value = false;
  }
}

onMounted(async () => {
  void loadAll();
  try {
    unlistenDownloadProgress = await listen<AiDownloadProgress>("ai-download-progress", (e) => {
      downloadProgress.value = e.payload;
    });
  } catch {
    /* ignore outside Tauri runtime */
  }
});

onBeforeUnmount(() => {
  unlistenDownloadProgress?.();
});
</script>

<template>
  <div v-loading="loading" class="studio-page-container">
    <!-- Card 0: Builtin Managed Model Runtime -->
    <section class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">内置小模型运行（免装 Ollama）</span>
        <div class="ai-header-actions">
          <el-tag v-if="builtinStatus?.running" type="success" size="small">
            运行中 · {{ builtinStatus.active_model_id }}
          </el-tag>
          <el-tag v-else :type="builtinStatus?.engine_installed ? 'info' : 'warning'" size="small">
            {{ builtinStatus?.engine_installed ? "引擎已就绪" : "未下载引擎" }}
          </el-tag>
          <el-button
            v-if="!builtinStatus?.engine_installed"
            type="primary"
            plain
            size="small"
            :loading="downloadingEngine"
            @click="downloadEngine"
          >
            下载推理引擎 (~15MB)
          </el-button>
          <el-button
            v-if="builtinStatus?.running"
            size="small"
            type="danger"
            plain
            :loading="startingBuiltin"
            @click="stopBuiltin"
          >
            停止运行
          </el-button>
        </div>
      </div>

      <div class="ai-builtin-body">
        <div v-if="downloadProgress" class="ai-progress-wrap">
          <div class="ai-progress-meta">
            <span>{{ downloadProgress.message }}</span>
            <span v-if="downloadProgress.total">
              {{ (downloadProgress.downloaded / 1048576).toFixed(1) }} /
              {{ (downloadProgress.total / 1048576).toFixed(1) }} MB
            </span>
          </div>
          <el-progress
            :percentage="downloadPercent(downloadProgress)"
            :indeterminate="!downloadProgress.total"
            :stroke-width="6"
          />
        </div>

        <div class="ai-model-list">
          <div v-for="model in builtinStatus?.models ?? []" :key="model.id" class="ai-model-row">
            <div class="ai-model-info">
              <strong>{{ model.name }}</strong>
              <span class="ai-model-size">{{ model.size_label }}</span>
            </div>
            <div class="ai-model-actions">
              <template v-if="model.installed">
                <el-button
                  v-if="builtinStatus?.active_model_id !== model.id"
                  type="primary"
                  size="small"
                  :disabled="!builtinStatus?.engine_installed"
                  :loading="startingBuiltin"
                  @click="startBuiltin(model.id)"
                >
                  启动
                </el-button>
                <el-tag v-else type="success" size="small">使用中</el-tag>
                <el-button
                  v-if="builtinStatus?.active_model_id !== model.id"
                  link
                  type="danger"
                  size="small"
                  @click="deleteModel(model.id)"
                >
                  删除
                </el-button>
              </template>
              <el-button
                v-else
                size="small"
                :loading="downloadingModelId === model.id"
                :disabled="Boolean(downloadingModelId) || downloadingEngine"
                @click="downloadModel(model.id)"
              >
                下载模型
              </el-button>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Card 1: Local Model Endpoint -->
    <section class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">本地模型服务</span>
        <div class="ai-header-actions">
          <el-tag
            v-if="connectionStatus"
            :type="connectionStatus.ok ? 'success' : 'warning'"
            size="small"
          >
            {{ connectionStatus.ok ? `已连接 (${connectionStatus.latency_ms}ms)` : "未连接" }}
          </el-tag>
          <el-switch v-model="aiConfig.enabled" aria-label="启用本地模型" />
        </div>
      </div>

      <div class="setting-group compact-settings-grid">
        <div class="setting-row">
          <div class="setting-lead">
            <span class="setting-label">OpenAI 兼容端点</span>
          </div>
          <div class="setting-control">
            <el-input
              v-model="aiConfig.endpoint"
              size="small"
              placeholder="http://127.0.0.1:11434/v1"
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-lead">
            <span class="setting-label">模型名称</span>
          </div>
          <div class="setting-control">
            <el-select
              v-if="connectionStatus?.models.length"
              v-model="aiConfig.model"
              size="small"
              filterable
              allow-create
              default-first-option
              style="width: 100%"
            >
              <el-option v-for="m in connectionStatus.models" :key="m" :label="m" :value="m" />
            </el-select>
            <el-input v-else v-model="aiConfig.model" size="small" placeholder="qwen2.5:0.5b" />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-lead">
            <span class="setting-label">API Key（可选）</span>
          </div>
          <div class="setting-control">
            <el-input
              v-model="aiConfig.api_key"
              size="small"
              type="password"
              show-password
              placeholder="本地服务通常留空"
            />
          </div>
        </div>
      </div>

      <div class="ai-card-footer">
        <el-button size="small" :loading="testing" @click="testConnection">测试连接</el-button>
        <el-button type="primary" size="small" :loading="saving" @click="saveConfig">
          保存配置
        </el-button>
      </div>
    </section>

    <!-- Card 2: Triggered Rime Lua Bridge -->
    <section class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">触发式输入纠错与润色（/fix、/ai）</span>
        <el-tag :type="luaStatus?.bridge_running ? 'success' : 'info'" size="small">
          {{ luaStatus?.bridge_running ? `桥接运行中 · ${luaStatus.bridge_url}` : "桥接未启动" }}
        </el-tag>
      </div>

      <div class="ai-bridge-body">
        <div class="ai-bridge-row">
          <div class="ai-bridge-controls">
            <el-switch v-model="aiConfig.bridge_enabled" aria-label="开启本地桥接服务" />
            <span class="ai-inline-label">开启本地桥接端口</span>
            <el-input-number
              v-model="aiConfig.bridge_port"
              size="small"
              :min="1024"
              :max="65535"
              :controls="false"
              style="width: 90px"
            />
            <el-button size="small" :loading="saving" @click="saveConfig">应用端口</el-button>
          </div>

          <div class="ai-bridge-actions">
            <el-button
              v-if="!luaStatus?.enabled"
              type="primary"
              plain
              size="small"
              :loading="togglingLua"
              @click="installLuaExtension"
            >
              安装 /fix 与 /ai 扩展
            </el-button>
            <template v-else>
              <el-button size="small" :loading="togglingLua" @click="uninstallLuaExtension">
                移除扩展
              </el-button>
              <el-button type="primary" size="small" @click="emit('deploy')">部署生效</el-button>
            </template>
          </div>
        </div>
      </div>
    </section>

    <!-- Card 3: Offline Optimization Tools -->
    <section class="setting-card">
      <div class="setting-card-header">
        <span class="setting-card-title">离线输入优化工具</span>
        <el-segmented
          v-model="activeTool"
          size="small"
          :options="[
            { label: '短语提取', value: 'phrases' },
            { label: '习惯纠错推荐', value: 'habits' },
            { label: '报错诊断', value: 'diagnostic' },
          ]"
        />
      </div>

      <div class="ai-tool-body">
        <template v-if="activeTool === 'phrases'">
          <el-input
            v-model="phraseInput"
            type="textarea"
            :rows="4"
            placeholder="粘贴笔记、专业术语或常用句子，本地模型将自动提取适合写入 custom_phrase.txt 的词条与拼音编码..."
          />
          <div class="ai-tool-actions">
            <el-button
              type="primary"
              size="small"
              :loading="extractingPhrases"
              @click="extractPhrases"
            >
              提取短语与编码
            </el-button>
            <el-button
              v-if="extractedPhrases.length"
              type="success"
              plain
              size="small"
              :loading="importingPhrases"
              @click="importExtractedPhrases"
            >
              全部导入到自定义短语 ({{ extractedPhrases.length }})
            </el-button>
          </div>

          <el-table v-if="extractedPhrases.length" :data="extractedPhrases" size="small" border>
            <el-table-column prop="text" label="短语" min-width="160" />
            <el-table-column prop="code" label="编码" width="140" />
            <el-table-column prop="weight" label="权重" width="90" />
          </el-table>
        </template>

        <template v-else-if="activeTool === 'habits'">
          <el-input
            v-model="habitInput"
            type="textarea"
            :rows="3"
            placeholder="输入常打错的拼音示例或习惯（例如：经常把 zhong 打成 zhomg，分不清 z/zh 和 an/ang）..."
          />
          <div class="ai-tool-actions">
            <el-button
              type="primary"
              size="small"
              :loading="analyzingHabits"
              @click="analyzeHabits"
            >
              分析并推荐规则
            </el-button>
            <el-button
              v-if="habitRecommendation"
              type="success"
              plain
              size="small"
              :loading="applyingHabits"
              @click="applyHabitRecommendation"
            >
              合并应用到快速设置
            </el-button>
          </div>

          <div v-if="habitRecommendation" class="ai-result-box">
            <p v-if="habitRecommendation.reason" class="ai-result-reason">
              {{ habitRecommendation.reason }}
            </p>
            <div class="ai-result-tags">
              <el-tag v-for="p in habitRecommendation.fuzzy_pairs" :key="p" size="small">
                模糊音: {{ p }}
              </el-tag>
              <el-tag
                v-for="t in habitRecommendation.typo_rules"
                :key="t"
                type="warning"
                size="small"
              >
                纠错: {{ t }}
              </el-tag>
            </div>
          </div>
        </template>

        <template v-else>
          <el-input
            v-model="diagnosticInput"
            type="textarea"
            :rows="4"
            placeholder="粘贴部署失败日志或 YAML 报错信息..."
          />
          <div class="ai-tool-actions">
            <el-button type="primary" size="small" :loading="diagnosing" @click="runDiagnostic">
              分析报错原因
            </el-button>
          </div>
          <pre v-if="diagnosticReply" class="ai-diagnostic-pre">{{ diagnosticReply }}</pre>
        </template>
      </div>
    </section>
  </div>
</template>

<style scoped>
.ai-header-actions {
  display: flex;
  align-items: center;
  gap: 10px;
}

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
  gap: 8px;
  padding: 0;
  border: 0;
}

.compact-settings-grid .setting-control {
  width: 100%;
}

.ai-card-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--color-line-soft);
}

.ai-bridge-body,
.ai-tool-body {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ai-bridge-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
}

.ai-bridge-controls,
.ai-bridge-actions,
.ai-tool-actions,
.ai-result-tags {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.ai-inline-label {
  font-size: 13px;
  color: var(--ink-700);
}

.ai-result-box {
  padding: 12px 14px;
  border-radius: var(--radius-sm);
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ai-result-reason {
  margin: 0;
  font-size: 13px;
  color: var(--ink-700);
  line-height: 1.5;
}

.ai-diagnostic-pre {
  margin: 0;
  padding: 12px 14px;
  border-radius: var(--radius-sm);
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
  color: var(--ink-800);
}

.ai-builtin-body {
  padding: 14px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ai-progress-wrap {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.ai-progress-meta {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  color: var(--color-muted);
}

.ai-model-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ai-model-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line-soft);
}

.ai-model-info {
  display: flex;
  align-items: baseline;
  gap: 10px;
  font-size: 13px;
  color: var(--ink-900);
}

.ai-model-size {
  font-size: 12px;
  color: var(--color-muted);
}

.ai-model-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
