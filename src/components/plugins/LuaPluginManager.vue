<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { saveWithConflict } from "../../utils/fileConflict";
import { resolveFileConflict } from "../../composables/resolveFileConflict";
import { api } from "../../api";
import { Edit, Refresh } from "@element-plus/icons-vue";
import type { LuaPluginInfo } from "../../types";
import { useLuaScriptEditor } from "../../composables/useLuaScriptEditor";
import { useErrorHandler } from "../../composables/useErrorHandler";
import { usePageDraft } from "../../composables/usePageDraft";
import { useStudioStore } from "../../stores/studio";

const emit = defineEmits<{
  change: [];
  deploy: [];
}>();

const studio = useStudioStore();
const loading = ref(false);
const toggling = ref<string | null>(null);
const plugins = ref<LuaPluginInfo[]>([]);
const editor = useLuaScriptEditor(
  (id) => withErrorHandling(() => api.readLuaScriptRevision(id)),
  (id, content, expected) =>
    withErrorHandling(async () => {
      const result = await saveWithConflict(
        expected,
        () => api.readLuaScriptRevision(id),
        async (revision) => {
          await studio.runSettingsWrite(() => api.saveLuaScriptContent(id, content, revision));
          return { content };
        },
        (previous, current) => resolveFileConflict(id, content, previous, current),
      );
      return result.kind === "saved"
        ? true
        : result.kind === "reload"
          ? { reload: result.revision }
          : false;
    }),
  () => {
    ElMessage.success("Lua 脚本已保存");
    emit("change");
  },
);
const {
  content: scriptContent,
  loading: loadingScript,
  saving: savingScript,
  editingPlugin,
  visible: editDialogVisible,
} = editor;

const { withErrorHandling } = useErrorHandler();
usePageDraft("quick", () => editDialogVisible.value && editor.dirty.value);

let confirmingClose = false;
async function closeScript() {
  if (savingScript.value || confirmingClose) return;
  if (editor.dirty.value) {
    confirmingClose = true;
    try {
      await ElMessageBox.confirm(
        "脚本有未保存的修改，关闭后将丢失这些内容。",
        "关闭 Lua 编辑器？",
        {
          type: "warning",
          confirmButtonText: "放弃修改",
          cancelButtonText: "继续编辑",
        },
      );
    } catch {
      return;
    } finally {
      confirmingClose = false;
    }
  }
  editDialogVisible.value = false;
}

function saveShortcut(event: KeyboardEvent) {
  if (
    !(event.ctrlKey || event.metaKey) ||
    event.altKey ||
    event.isComposing ||
    event.keyCode === 229 ||
    event.key.toLowerCase() !== "s"
  )
    return;
  event.preventDefault();
  if (!event.repeat && !confirmingClose && !studio.mutationBusy && editor.dirty.value)
    void editor.save();
}

async function loadPlugins() {
  if (loading.value || toggling.value) return;
  loading.value = true;
  try {
    const list = await withErrorHandling(() => api.listLuaPlugins());
    if (list) {
      plugins.value = list;
    }
  } finally {
    loading.value = false;
  }
}

async function handleToggle(plugin: LuaPluginInfo, enabled: boolean) {
  if (loading.value || toggling.value) return;
  toggling.value = plugin.id;
  try {
    const result = await withErrorHandling(() =>
      studio.runSettingsWrite(() => api.toggleLuaPlugin(plugin.id, enabled)),
    );
    if (result) {
      plugins.value = result;
      ElMessage.success(`${plugin.name} 已${enabled ? "启用" : "禁用"}，点击右上角部署即可生效`);
      emit("change");
    }
  } finally {
    toggling.value = null;
  }
}

const openScriptEditor = editor.open;
const saveScript = editor.save;
onUnmounted(editor.cancelLoad);

onMounted(() => {
  loadPlugins();
});

defineExpose({
  loadPlugins,
});
</script>

<template>
  <div class="lua-plugin-manager panel">
    <div class="panel-header">
      <div>
        <h2>Lua 扩展脚本管理</h2>
        <p>启用或微调小狼毫 Lua 动态脚本扩展，增强输入法实时运算与动态功能。</p>
      </div>
      <el-button :icon="Refresh" circle size="small" :loading="loading" @click="loadPlugins" />
    </div>

    <div v-loading="loading" class="plugin-cards-grid">
      <div
        v-for="plugin in plugins"
        :key="plugin.id"
        class="plugin-card"
        :class="{ active: plugin.enabled }"
      >
        <div class="card-header">
          <div class="plugin-title-row">
            <span class="plugin-name">{{ plugin.name }}</span>
            <el-tag size="small" :type="plugin.enabled ? 'success' : 'info'">
              {{ plugin.enabled ? "已启用" : "未启用" }}
            </el-tag>
          </div>
          <el-switch
            :model-value="plugin.enabled"
            :loading="toggling === plugin.id"
            :disabled="studio.mutationBusy || loading || toggling !== null"
            @change="(val: boolean | string | number) => handleToggle(plugin, Boolean(val))"
          />
        </div>

        <p class="plugin-desc">{{ plugin.description }}</p>

        <div class="plugin-preview-box">
          <span class="preview-label">触发规则：</span>
          <code>{{ plugin.trigger_preview }}</code>
        </div>

        <div class="card-footer">
          <span class="file-name">{{ plugin.file_name }}</span>
          <el-button
            link
            type="primary"
            size="small"
            :disabled="loadingScript || savingScript"
            :icon="Edit"
            @click="openScriptEditor(plugin)"
          >
            编辑脚本
          </el-button>
        </div>
      </div>
    </div>

    <!-- Script Editor Dialog -->
    <el-dialog
      v-model="editDialogVisible"
      :title="`编辑 Lua 脚本 - ${editingPlugin?.name} (${editingPlugin?.file_name})`"
      width="640px"
      append-to-body
      top="5vh"
      :before-close="closeScript"
      :close-on-click-modal="false"
      :show-close="!savingScript"
    >
      <div v-loading="loadingScript" class="script-editor-body">
        <el-input
          v-model="scriptContent"
          type="textarea"
          :rows="14"
          placeholder="-- Lua Script"
          class="code-textarea"
          aria-label="Lua 脚本内容"
          spellcheck="false"
          @keydown="saveShortcut"
        />
      </div>
      <template #footer>
        <el-button :disabled="savingScript" @click="closeScript">关闭</el-button>
        <el-button
          type="primary"
          :loading="savingScript"
          :disabled="loadingScript || !editor.dirty.value || studio.mutationBusy"
          title="保存脚本 (Ctrl+S)"
          @click="saveScript"
        >
          保存脚本
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.lua-plugin-manager {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
}

.panel-header h2 {
  font-size: 16px;
  font-weight: 600;
  color: var(--ink-900, #0f172a);
  margin: 0 0 4px 0;
}

.panel-header p {
  font-size: 13px;
  color: var(--color-muted, #64748b);
  margin: 0;
}

.plugin-cards-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 16px;
}

.plugin-card {
  background: var(--color-surface, #ffffff);
  border: 1px solid var(--color-line, #e2e8f0);
  border-radius: var(--radius-md, 12px);
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  transition: all 0.2s ease;
}

.plugin-card.active {
  border-color: var(--brand-400, #60a5fa);
  box-shadow: var(--shadow-sm, 0 1px 3px rgba(0, 0, 0, 0.05));
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.plugin-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.plugin-name {
  font-size: 14px;
  font-weight: 600;
  color: var(--ink-800, #1e293b);
}

.plugin-desc {
  font-size: 12px;
  color: var(--color-muted, #64748b);
  margin: 0;
  line-height: 1.5;
  flex: 1;
}

.plugin-preview-box {
  background: var(--color-surface-soft, #f8fafc);
  padding: 6px 10px;
  border-radius: var(--radius-xs, 6px);
  font-size: 12px;
  display: flex;
  align-items: center;
  gap: 6px;
}

.preview-label {
  color: var(--color-muted, #64748b);
}

.plugin-preview-box code {
  font-family: var(--font-mono, monospace);
  color: var(--brand-700, #1d4ed8);
  font-weight: 500;
}

.card-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  border-top: 1px solid var(--color-line-soft, #edf2f7);
  padding-top: 8px;
  margin-top: 4px;
}

.file-name {
  font-size: 11px;
  font-family: var(--font-mono, monospace);
  color: var(--color-muted, #64748b);
}

.script-editor-body {
  margin-bottom: 8px;
}

.code-textarea :deep(textarea) {
  font-family: var(--font-mono, monospace);
  font-size: 13px;
  line-height: 1.5;
  background: var(--color-surface-soft);
  color: var(--ink-900);
  caret-color: var(--accent-readable);
  tab-size: 2;
}
</style>
