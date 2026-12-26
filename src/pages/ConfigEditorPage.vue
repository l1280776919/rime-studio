<script setup lang="ts">
import { useRoute } from "vue-router";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { api } from "../api";
import { EditorView, basicSetup } from "codemirror";
import { yaml } from "@codemirror/lang-yaml";
import { oneDark } from "@codemirror/theme-one-dark";
import { Compartment, EditorState } from "@codemirror/state";
import {
  Document,
  FolderOpened,
  MagicStick,
  Refresh,
  Search,
  Select,
} from "@element-plus/icons-vue";
import { saveWithConflict } from "../utils/fileConflict";
import { resolveFileConflict } from "../composables/resolveFileConflict";
import { useConfigDocument } from "../composables/useConfigDocument";
import { useErrorHandler } from "../composables/useErrorHandler";
import { useSaveShortcut } from "../composables/useSaveShortcut";
import { useTheme } from "../composables/useTheme";
import { useStudioStore } from "../stores/studio";
import type { FileStatus, RimeEnvironment } from "../types";

const route = useRoute();
const props = defineProps<{ env?: RimeEnvironment }>();
const emit = defineEmits<{ saved: []; deploy: []; dirtyChange: [dirty: boolean] }>();
const { withErrorHandling } = useErrorHandler();
const { isDark } = useTheme();
const studio = useStudioStore();

const files = shallowRef<FileStatus[]>([]);
const listing = ref(false);
const listFailed = ref(false);
const confirming = ref(false);
let listVersion = 0;
const editor = useConfigDocument(
  (name) =>
    withErrorHandling(async () => {
      const revision = await api.readConfigFileRevision(name);
      if (revision.content === null) throw new Error(`文件已不存在，请刷新文件列表：${name}`);
      return revision;
    }),
  (name, draft, expected) =>
    withErrorHandling(async () => {
      const result = await saveWithConflict(
        expected,
        () => api.readConfigFileRevision(name),
        async (revision) => {
          try {
            await studio.runSettingsWrite(() => api.writeConfigFileContent(name, draft, revision));
          } catch (error) {
            if (content.value === draft && error instanceof Error) {
              const location = /第 (\d+) 行，第 (\d+) 列/.exec(error.message);
              if (location) focusLocation(Number(location[1]), Number(location[2]));
            }
            throw error;
          }
          return { content: draft };
        },
        (previous, current) => resolveFileConflict(name, draft, previous, current),
      );
      return result.kind === "saved"
        ? true
        : result.kind === "reload"
          ? { reload: result.revision }
          : false;
    }),
  replaceEditorContent,
);
const { selectedFile, content, dirty, saving, loading } = editor;
const fileSearch = ref("");
const sidebarTab = ref<"key" | "all">("key");
const fileSidebar = ref<HTMLElement>();
const busy = computed(() => loading.value || saving.value || listing.value || confirming.value);
const canSave = computed(
  () => dirty.value && !!selectedFile.value && !busy.value && !studio.mutationBusy,
);

const editorContainer = ref<HTMLDivElement>();
let editorView: EditorView | null = null;
const editorTheme = new Compartment();
const cursor = ref({ line: 1, column: 1 });
const lineEnding = ref("\n");
const editorPhrases = EditorState.phrases.of({
  Find: "查找",
  Replace: "替换",
  next: "下一个",
  previous: "上一个",
  all: "全选",
  "match case": "区分大小写",
  regexp: "正则表达式",
  "by word": "全词匹配",
  replace: "替换",
  "replace all": "全部替换",
  close: "关闭",
  "Go to line": "跳转到行",
  go: "跳转",
});

type KeyConfigFile = {
  name: string;
  label: string;
  role: string;
};

const KEY_CONFIG_FILES: KeyConfigFile[] = [
  {
    name: "default.custom.yaml",
    label: "默认方案配置",
    role: "当前方案、候选数、按键绑定",
  },
  {
    name: "weasel.custom.yaml",
    label: "小狼毫外观配置",
    role: "主题、字号、候选窗方向",
  },
  {
    name: "rime_ice.custom.yaml",
    label: "雾凇组件配置",
    role: "Emoji、繁简、标点、全角开关",
  },
  {
    name: "custom_phrase.txt",
    label: "自定义短语",
    role: "短语、编码、权重",
  },
  {
    name: "rime_ice.schema.yaml",
    label: "雾凇方案",
    role: "雾凇输入方案入口",
  },
  {
    name: "rime_ice.dict.yaml",
    label: "雾凇主词库",
    role: "雾凇基础词条",
  },
  {
    name: "sogou_ext.dict.yaml",
    label: "搜狗扩展词库",
    role: "导入词库条目",
  },
];

const filesByName = computed(() => new Map(files.value.map((file) => [file.name, file])));
const keyFileRows = computed(() =>
  KEY_CONFIG_FILES.map((meta) => ({
    ...meta,
    file: filesByName.value.get(meta.name),
  })),
);
const filteredAllFiles = computed(() => {
  const query = fileSearch.value.trim().toLowerCase().replaceAll("\\", "/");
  if (!query) return files.value;
  return files.value.filter((file) => file.name.toLowerCase().includes(query));
});
const fileFormat = computed(() => {
  const name = selectedFile.value?.name ?? "";
  if (isYamlFile(name)) return "YAML";
  return name.endsWith(".lua") ? "Lua" : "纯文本";
});

function isYamlFile(name: string) {
  return name.endsWith(".yaml") || name.endsWith(".yml");
}

function baseName(name: string) {
  return name.slice(name.lastIndexOf("/") + 1);
}

// Only replace CodeMirror's state after an accepted read or an explicit conflict reload.
// Failed saves and theme changes must keep the selection, scroll position and undo history.
function replaceEditorContent(file: FileStatus, text: string) {
  if (!editorContainer.value) return;
  lineEnding.value = text.match(/\r\n?|\n/)?.[0] ?? "\n";
  cursor.value = { line: 1, column: 1 };
  const state = EditorState.create({
    doc: text,
    extensions: [
      basicSetup,
      editorPhrases,
      editorTheme.of(isDark.value ? oneDark : []),
      isYamlFile(file.name) ? yaml() : [],
      EditorView.contentAttributes.of({ "aria-label": "编辑 " + file.name }),
      EditorView.updateListener.of((update) => {
        const { doc, selection } = update.state;
        if (update.docChanged) {
          // CodeMirror internally uses LF. Preserve the file's original Windows line endings.
          content.value = doc.sliceString(0, doc.length, lineEnding.value);
        }
        if (update.docChanged || update.selectionSet) {
          const line = doc.lineAt(selection.main.head);
          cursor.value = { line: line.number, column: selection.main.head - line.from + 1 };
        }
      }),
    ],
  });
  if (editorView) editorView.setState(state);
  else editorView = new EditorView({ state, parent: editorContainer.value });
}

watch(isDark, (dark) => {
  editorView?.dispatch({ effects: editorTheme.reconfigure(dark ? oneDark : []) });
});

function focusLocation(line: number, column = 1) {
  if (!editorView || !Number.isInteger(line) || line < 1) return;
  const doc = editorView.state.doc;
  const target = doc.line(Math.min(line, doc.lines));
  const offset = Number.isInteger(column) && column > 0 ? column - 1 : 0;
  const anchor = Math.min(target.from + offset, target.to);
  editorView.dispatch({
    selection: { anchor },
    effects: EditorView.scrollIntoView(anchor, { y: "center" }),
  });
  editorView.focus();
}

async function selectFile(file: FileStatus, reload = false) {
  if (saving.value || listing.value || confirming.value) return false;
  if (loading.value) editor.cancelRead();
  if (!reload && selectedFile.value?.name === file.name) return true;

  if (dirty.value) {
    const draft = content.value;
    const path = route.fullPath;
    confirming.value = true;
    try {
      await ElMessageBox.confirm(
        `「${selectedFile.value?.name}」有未保存的修改，继续将丢弃这些修改。`,
        reload ? "重新读取文件" : "切换文件",
        {
          confirmButtonText: reload ? "丢弃并重读" : "丢弃并切换",
          cancelButtonText: "继续编辑",
          closeOnHashChange: false,
          type: "warning",
        },
      );
    } catch {
      return false;
    } finally {
      confirming.value = false;
    }
    if (draft !== content.value || path !== route.fullPath) return false;
  }
  return editor.load(file);
}

async function refreshFileList(openTarget = false) {
  const version = ++listVersion;
  listing.value = true;
  const result = await withErrorHandling(() => api.listYamlConfigFiles());
  if (version !== listVersion) return;
  listing.value = false;
  listFailed.value = !result;
  if (!result) return;
  files.value = result;

  // Refreshing the list by itself must not overwrite the current editor buffer.
  const requested = openTarget && typeof route.query.file === "string" ? route.query.file : "";
  if (!requested && (selectedFile.value || loading.value)) return;
  // A directory may contain only large dictionaries. Avoid opening one just by visiting the page.
  const file = requested
    ? filesByName.value.get(requested)
    : (filesByName.value.get("default.custom.yaml") ??
      files.value.find((item) => !item.name.endsWith(".dict.yaml")));
  if (!file) {
    if (requested) ElMessage.warning("未找到诊断文件，请检查文件是否已移动：" + requested);
    if (!selectedFile.value && files.value.length) sidebarTab.value = "all";
    return;
  }

  if (!(await selectFile(file)) || version !== listVersion) return;
  if (!KEY_CONFIG_FILES.some((item) => item.name === file.name)) sidebarTab.value = "all";
  if (sidebarTab.value === "all") fileSearch.value = "";
  await nextTick();
  if (version !== listVersion || selectedFile.value?.name !== file.name) return;
  fileSidebar.value?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "nearest" });
  if (requested) focusLocation(Number(route.query.line ?? 1), Number(route.query.column ?? 1));
}

async function handleSave(): Promise<boolean> {
  if (!canSave.value || !selectedFile.value || !(await editor.save())) return false;
  if (dirty.value) {
    ElMessage.warning("已保存上一次提交的内容。编辑器里还有新修改，请再次保存。");
  } else {
    ElMessage.success({
      message: "已保存 " + baseName(selectedFile.value.name),
      grouping: true,
      duration: 1800,
    });
  }
  emit("saved");
  return true;
}

async function handleDeploy() {
  if (busy.value || studio.mutationBusy || !props.env?.deployer_path || !selectedFile.value) return;
  if (dirty.value) {
    confirming.value = true;
    try {
      await ElMessageBox.confirm(
        `「${selectedFile.value.name}」有未保存的修改。保存成功后再部署？`,
        "保存并部署",
        { confirmButtonText: "保存并部署", cancelButtonText: "取消" },
      );
    } catch {
      return;
    } finally {
      confirming.value = false;
    }
    if (!(await handleSave()) || dirty.value) return;
  }
  emit("deploy");
}

async function handleRefresh() {
  if (busy.value || !selectedFile.value) return;
  if (await selectFile(selectedFile.value, true)) ElMessage.success("已重新读取文件");
}

async function selectFirstMatch(event: KeyboardEvent) {
  const first = filteredAllFiles.value[0];
  if (!first || event.isComposing || event.keyCode === 229 || event.repeat) return;
  event.preventDefault();
  if (await selectFile(first)) {
    await nextTick();
    editorView?.focus();
  }
}

function moveFileFocus(event: KeyboardEvent) {
  if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
  const list = event.currentTarget as HTMLElement;
  const buttons = Array.from(list.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
  const index = buttons.indexOf(event.target as HTMLButtonElement);
  if (index < 0) return;
  event.preventDefault();
  const next = event.key === "ArrowDown" ? index + 1 : index - 1;
  if (event.key === "Home") buttons[0].focus();
  else if (event.key === "End") buttons[buttons.length - 1].focus();
  else buttons[next]?.focus();
}

useSaveShortcut(handleSave);
watch(dirty, (value) => emit("dirtyChange", value), { immediate: true });
watch(
  () => props.env?.user_dir,
  (newDir, oldDir) => {
    if (newDir && oldDir && newDir !== oldDir) void refreshFileList();
  },
);
watch(
  () => route.fullPath,
  () => {
    if (route.path === "/editor" && typeof route.query.file === "string") {
      editor.cancelRead();
      void refreshFileList(true);
    }
  },
);
onMounted(() => void refreshFileList(true));
onBeforeUnmount(() => {
  ++listVersion;
  editor.cancelLoad();
  editorView?.destroy();
  editorView = null;
});
</script>

<template>
  <section class="config-editor-grid" aria-label="配置文件编辑器">
    <aside ref="fileSidebar" class="file-sidebar" aria-label="配置文件" :aria-busy="listing">
      <div class="file-sidebar-header">
        <h3>
          配置文件 <span class="file-count">{{ files.length }}</span>
        </h3>
        <div class="header-actions">
          <el-button
            :icon="FolderOpened"
            circle
            size="small"
            title="打开 Rime 用户目录"
            aria-label="打开 Rime 用户目录"
            @click="withErrorHandling(() => api.openRimeUserDir())"
          />
          <el-button
            :icon="Refresh"
            circle
            size="small"
            title="刷新文件列表，保留编辑内容"
            aria-label="刷新文件列表"
            :loading="listing"
            :disabled="busy"
            @click="refreshFileList()"
          />
        </div>
      </div>

      <div class="sidebar-tabs">
        <el-radio-group v-model="sidebarTab" size="small" aria-label="文件范围">
          <el-radio-button value="key">核心配置</el-radio-button>
          <el-radio-button value="all">全部文件</el-radio-button>
        </el-radio-group>
      </div>

      <div v-if="listFailed" class="list-error" role="alert">
        文件列表读取失败
        <el-button link type="primary" :disabled="busy" @click="refreshFileList()">重试</el-button>
      </div>
      <div v-if="sidebarTab === 'key'" class="file-list key-files-list" @keydown="moveFileFocus">
        <button
          v-for="item in keyFileRows"
          :key="item.name"
          type="button"
          class="key-file-card"
          :class="{ active: selectedFile?.name === item.name, missing: !item.file?.exists }"
          :aria-current="selectedFile?.name === item.name ? 'true' : undefined"
          :disabled="!item.file?.exists || saving || listing || confirming"
          :title="item.file?.path ?? item.role"
          @click="item.file && selectFile(item.file)"
        >
          <span class="card-top">
            <span class="card-label">{{ item.label }}</span>
            <span v-if="!item.file?.exists" class="missing-label">未生成</span>
            <span
              v-else-if="selectedFile?.name === item.name && dirty"
              class="file-dirty-dot"
              aria-label="已修改"
            />
          </span>
          <span class="card-name">{{ item.name }}</span>
          <span class="card-role">{{ item.role }}</span>
        </button>
      </div>

      <div v-else class="all-files-wrapper">
        <div class="search-input-box">
          <el-input
            v-model="fileSearch"
            size="small"
            placeholder="搜索文件名或路径"
            aria-label="搜索文件名或路径"
            :prefix-icon="Search"
            clearable
            @keydown.enter="selectFirstMatch"
          />
        </div>
        <div v-if="filteredAllFiles.length" class="file-list" @keydown="moveFileFocus">
          <button
            v-for="file in filteredAllFiles"
            :key="file.name"
            type="button"
            class="file-list-item"
            :class="{ active: selectedFile?.name === file.name }"
            :title="file.name"
            :disabled="saving || listing || confirming"
            :aria-current="selectedFile?.name === file.name ? 'true' : undefined"
            @click="selectFile(file)"
          >
            <el-icon><Document /></el-icon>
            <span class="file-list-name">
              <span>{{ baseName(file.name) }}</span>
              <small v-if="file.name.includes('/')">{{
                file.name.slice(0, file.name.lastIndexOf("/"))
              }}</small>
            </span>
            <span
              v-if="selectedFile?.name === file.name && dirty"
              class="file-dirty-dot"
              aria-label="已修改"
            />
          </button>
        </div>
        <div v-else-if="!listing && !listFailed" class="file-empty">
          {{ fileSearch ? "没有匹配的文件" : "目录中暂无可编辑文件" }}
          <el-button v-if="fileSearch" link type="primary" @click="fileSearch = ''"
            >清除搜索</el-button
          >
        </div>
      </div>
    </aside>

    <section class="editor-main" aria-label="编辑区" :aria-busy="loading || saving">
      <header class="editor-header">
        <div class="editor-title">
          <div class="editor-title-line">
            <h2 :title="selectedFile?.name">
              {{ selectedFile ? baseName(selectedFile.name) : "配置编辑器" }}
            </h2>
            <span v-if="dirty" class="dirty-label">未保存</span>
          </div>
          <p v-if="selectedFile" :title="selectedFile.path">{{ selectedFile.path }}</p>
        </div>
        <div class="editor-actions">
          <el-button
            :icon="Refresh"
            :disabled="busy || !selectedFile"
            size="small"
            title="从磁盘重新读取当前文件"
            @click="handleRefresh"
            >重新读取</el-button
          >
          <el-button
            :icon="Select"
            :loading="saving"
            :disabled="!canSave"
            size="small"
            title="保存当前文件 (Ctrl+S)"
            aria-keyshortcuts="Control+S"
            @click="handleSave"
            >保存</el-button
          >
          <el-button
            type="primary"
            :icon="MagicStick"
            :disabled="busy || !selectedFile || studio.mutationBusy || !env?.deployer_path"
            :loading="studio.deploying"
            :title="env?.deployer_path ? '保存当前文件并部署小狼毫' : '请先配置小狼毫部署器'"
            size="small"
            @click="handleDeploy"
            >{{ dirty ? "保存并部署" : "重新部署" }}</el-button
          >
        </div>
      </header>

      <div class="editor-body">
        <div v-if="loading || (listing && !selectedFile)" class="editor-loading" role="status">
          <el-icon class="is-loading"><Refresh /></el-icon>
          {{ loading ? "正在读取文件内容…" : "正在获取文件列表…" }}
        </div>
        <div v-else-if="!selectedFile" class="editor-placeholder">
          <el-empty
            :image-size="76"
            :description="
              files.length
                ? '选择左侧文件开始编辑'
                : listFailed
                  ? '无法读取文件列表'
                  : '暂无可编辑的 YAML、TXT 或 Lua 文件'
            "
          >
            <el-button size="small" :icon="Refresh" :disabled="busy" @click="refreshFileList(true)">
              刷新文件列表
            </el-button>
          </el-empty>
        </div>
        <div v-show="selectedFile && !loading" ref="editorContainer" class="codemirror-host" />
      </div>
      <footer v-if="selectedFile" class="editor-status">
        <span>第 {{ cursor.line }} 行，第 {{ cursor.column }} 列</span>
        <span
          >{{ fileFormat }} ·
          {{ lineEnding === "\r\n" ? "CRLF" : lineEnding === "\r" ? "CR" : "LF" }}</span
        >
        <span class="editor-shortcuts">Ctrl+F 查找</span>
        <span>Ctrl+S 保存</span>
      </footer>
    </section>
  </section>
</template>

<style scoped>
.config-editor-grid {
  display: grid;
  grid-template-columns: clamp(218px, 28%, 290px) minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  height: 100%;
  min-height: 0;
  overflow: hidden;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-md);
  background: var(--color-surface);
}

.file-sidebar,
.editor-main,
.all-files-wrapper {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}

.file-sidebar {
  background: var(--color-surface-soft);
  border-right: 1px solid var(--color-line);
}

.file-sidebar-header,
.editor-header,
.card-top,
.editor-title-line,
.editor-status,
.header-actions,
.editor-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}

.file-sidebar-header,
.editor-header {
  justify-content: space-between;
  min-height: 62px;
  padding: 10px 14px;
  border-bottom: 1px solid var(--color-line);
}

.file-sidebar-header h3,
.editor-title h2 {
  margin: 0;
  font-size: 14px;
  font-weight: 650;
  color: var(--ink-900);
}

.file-count {
  margin-left: 4px;
  font-size: 12px;
  font-weight: 500;
  color: var(--color-muted);
}

.header-actions .el-button,
.editor-actions .el-button {
  margin: 0;
}

.sidebar-tabs {
  padding: 10px 12px 0;
}

.sidebar-tabs :deep(.el-radio-group),
.sidebar-tabs :deep(.el-radio-button__inner) {
  width: 100%;
}

.sidebar-tabs :deep(.el-radio-button) {
  flex: 1;
  --el-radio-button-checked-text-color: var(--workbench-button-text, var(--el-color-white));
}

.file-list {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
  overflow: auto;
  padding: 8px;
  min-height: 0;
}

.key-file-card,
.file-list-item {
  flex: none;
  display: flex;
  text-align: left;
  color: var(--ink-700);
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: transparent;
  transition:
    background-color var(--transition-fast),
    border-color var(--transition-fast);
}

.key-file-card {
  flex-direction: column;
  padding: 8px 10px;
  gap: 3px;
  line-height: 1.4;
}

.key-file-card:hover:enabled,
.file-list-item:hover:enabled {
  background: var(--color-surface-hover);
}

.key-file-card.active,
.file-list-item.active {
  background: var(--color-accent-soft);
  color: var(--ink-900);
  border-color: var(--brand-300);
}

.key-file-card:focus-visible,
.file-list-item:focus-visible {
  outline: 2px solid var(--color-accent);
  outline-offset: 1px;
}

.key-file-card.missing {
  cursor: not-allowed;
}

.card-top {
  width: 100%;
  justify-content: space-between;
}

.card-label {
  font-size: 13px;
  font-weight: 650;
  color: var(--ink-900);
}

.card-name {
  font: 12px var(--font-mono);
  overflow-wrap: anywhere;
}

.missing .card-label,
.missing-label,
.card-role {
  color: var(--color-muted);
}

.missing-label,
.card-role {
  font-size: 11px;
}

.all-files-wrapper {
  flex: 1;
}

.search-input-box {
  padding: 10px 12px 0;
}

.file-list-item {
  align-items: center;
  padding: 6px 8px;
  gap: 7px;
  font-size: 13px;
}

.file-list-name > *,
.editor-title h2,
.editor-title p {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.file-list-name {
  display: grid;
  min-width: 0;
  flex: 1;
}

.file-list-name small {
  font-size: 11px;
  font-weight: 400;
  color: var(--color-muted);
}

.file-dirty-dot {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-warning);
}

.list-error,
.file-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 12px;
  padding: 15px 6px;
  color: var(--ink-600);
}

.editor-header {
  flex-wrap: wrap;
  flex-shrink: 0;
}

.editor-title {
  flex: 1 1 168px;
  min-width: 0;
}

.editor-title p {
  margin: 2px 0 0;
  font: 12px var(--font-mono);
  color: var(--color-muted);
}

.dirty-label {
  flex: none;
  font-size: 11px;
  font-weight: 600;
  color: var(--ink-800);
  border-bottom: 2px solid var(--color-warning);
}

.editor-actions {
  flex-wrap: wrap;
}

.editor-actions .el-button {
  height: 30px;
  padding: 0 10px;
  font-size: 13px;
}

.editor-body {
  flex: 1;
  min-height: 0;
}

.codemirror-host,
.codemirror-host :deep(.cm-editor) {
  height: 100%;
}

.codemirror-host :deep(.cm-editor) {
  font-size: 14px;
}

.codemirror-host :deep(.cm-scroller) {
  font-family: var(--font-mono);
  line-height: 1.6;
  overscroll-behavior: contain;
}

.codemirror-host :deep(.cm-focused) {
  outline: 1px solid var(--brand-300);
  outline-offset: -1px;
}

.codemirror-host :deep(.cm-panel.cm-search) {
  padding: 6px 26px 6px 10px;
  background: var(--color-surface-soft);
  color: var(--ink-800);
  font: 12px/1.5 var(--font-sans);
}

.codemirror-host :deep(.cm-panel.cm-search label) {
  font-size: inherit;
}

.codemirror-host :deep(.cm-panel .cm-textfield),
.codemirror-host :deep(.cm-panel .cm-button) {
  padding: 3px 6px;
  color: var(--ink-800);
  background: var(--color-surface);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-xs);
  font: inherit;
}

.codemirror-host :deep(.cm-panel .cm-button:hover) {
  background: var(--color-surface-hover);
}

.codemirror-host :deep(.cm-panel.cm-search button[name="close"]) {
  width: 24px;
  height: 30px;
  background: transparent;
  color: var(--ink-700);
  font-size: 16px;
}

html:not([data-theme="dark"]) .codemirror-host :deep(.cm-gutters) {
  background: var(--color-surface-soft);
  color: var(--color-muted);
  border-color: var(--color-line);
}

.editor-status {
  padding: 4px 12px;
  border-top: 1px solid var(--color-line);
  gap: 14px;
  flex-wrap: wrap;
  color: var(--color-muted);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.editor-shortcuts {
  margin-left: auto;
}

.editor-loading,
.editor-placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  overflow: auto;
  color: var(--color-muted);
  gap: 8px;
}
</style>
