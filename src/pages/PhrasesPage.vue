<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { ElMessage, ElMessageBox, type InputInstance, type TableInstance } from "element-plus";
import { useStudioStore } from "../stores/studio";
import { api } from "../api";
import SettingsSaveBar from "../components/common/SettingsSaveBar.vue";
import { useSaveShortcut } from "../composables/useSaveShortcut";
import { usePageDraft } from "../composables/usePageDraft";
import {
  CopyDocument,
  Delete,
  Download,
  EditPen,
  FolderOpened,
  MagicStick,
  Plus,
  Refresh,
  Search,
} from "@element-plus/icons-vue";
import type { PhraseEntry, RimeEnvironment } from "../types";
import { useErrorHandler } from "../composables/useErrorHandler";
import { useConfigReload } from "../composables/useConfigReload";
import { saveWithConflict } from "../utils/fileConflict";
import { resolveFileConflict } from "../composables/resolveFileConflict";
import { usePhraseDocument } from "../composables/usePhraseDocument";
import {
  countDuplicatePhrases,
  dedupePhrases,
  importPhrases,
  paginateItems,
  isValidPhrase,
  phraseValidationError,
  previewPhraseImport,
} from "../utils/phrases";

const props = defineProps<{
  env?: RimeEnvironment;
}>();

const emit = defineEmits<{
  saved: [];
  deploy: [];
}>();

function phrasesAsTsv(rows: PhraseEntry[]) {
  return rows.map((entry) => `${entry.text}\t${entry.code}\t${entry.weight}`).join("\n");
}

const { withErrorHandling } = useErrorHandler();
const document = usePhraseDocument(
  () => withErrorHandling(() => api.readPhraseDocument()),
  (entries, expected) =>
    withErrorHandling(async () => {
      const result = await saveWithConflict(
        expected,
        () => api.readConfigFileRevision("custom_phrase.txt"),
        (revision) => studio.runSettingsWrite(() => api.saveCustomPhrases(entries, revision)),
        (previous, current) =>
          resolveFileConflict("custom_phrase.txt", phrasesAsTsv(entries), previous, current),
      );
      if (result.kind === "keep") return false;
      if (result.kind === "reload") {
        const latest = await api.readPhraseDocument();
        return { reload: latest.entries, revision: latest.revision };
      }
      return { saved: result.revision };
    }),
);
const { entries, loading, ready, dirty, saving } = document;
const searchQuery = ref("");
const studio = useStudioStore();
const canEdit = computed(
  () => ready.value && !loading.value && !saving.value && !studio.mutationBusy,
);
const phraseTable = shallowRef<TableInstance>();
const phraseInput = shallowRef<InputInstance>();
const importInput = shallowRef<InputInstance>();
const showEditor = ref(false);
const editingEntry = ref<PhraseEntry | null>(null);
const editDraft = ref<PhraseEntry>({ text: "", code: "", weight: 1 });
const draftError = computed(() => phraseValidationError(editDraft.value));
const showImportDialog = ref(false);
const importText = ref("");
usePageDraft(
  "phrases",
  () =>
    dirty.value ||
    (showImportDialog.value && !!importText.value) ||
    (showEditor.value &&
      (editDraft.value.text !== (editingEntry.value?.text ?? "") ||
        editDraft.value.code !== (editingEntry.value?.code ?? "") ||
        editDraft.value.weight !== (editingEntry.value?.weight ?? 1))),
);
const importPreview = shallowRef<ReturnType<typeof previewPhraseImport>>();
const skipInvalid = ref(false);
const canImport = computed(
  () =>
    canEdit.value &&
    !!importPreview.value?.entries.length &&
    (!importPreview.value.invalid || skipInvalid.value),
);

const sortState = ref<{ prop?: string; order?: "ascending" | "descending" | null }>({});
const pageSizes = [50, 100, 200];
const phrasePage = ref(1);
const phrasePageSize = ref(pageSizes[0]);

const phrasePath = computed(() =>
  props.env?.user_dir ? `${props.env.user_dir}\\custom_phrase.txt` : "custom_phrase.txt",
);
const filteredEntries = computed(() => {
  let list = entries.value;
  const q = searchQuery.value.trim().toLowerCase();
  if (q) {
    list = list.filter((e) => e.text.toLowerCase().includes(q) || e.code.toLowerCase().includes(q));
  }
  const { prop, order } = sortState.value;
  if (!prop || !order) return list;

  const multiplier = order === "ascending" ? 1 : -1;
  return [...list].sort((a, b) => {
    if (prop === "text") return multiplier * a.text.localeCompare(b.text);
    if (prop === "code") return multiplier * (a.code || "").localeCompare(b.code || "");
    if (prop === "weight") return multiplier * (a.weight - b.weight);
    return 0;
  });
});
const pagedEntries = computed(() =>
  paginateItems(filteredEntries.value, phrasePage.value, phrasePageSize.value),
);

watch(
  [searchQuery, phrasePageSize],
  () => {
    phrasePage.value = 1;
  },
  { flush: "sync" },
);
watch(
  [phrasePage, phrasePageSize, searchQuery, sortState],
  () => {
    phraseTable.value?.setScrollTop(0);
  },
  { flush: "post" },
);
watch(
  () => pagedEntries.value.page,
  (page) => {
    phrasePage.value = page;
  },
);

function handleSortChange(sort: { prop?: string; order?: "ascending" | "descending" | null }) {
  sortState.value = { prop: sort.prop, order: sort.order };
  phrasePage.value = 1;
}
const duplicateCount = computed(() => countDuplicatePhrases(entries.value));
const parsedDuplicateCount = computed(() =>
  importPreview.value
    ? countDuplicatePhrases(entries.value.concat(importPreview.value.entries))
    : 0,
);

let confirmingRefresh = false;

async function loadPhrases() {
  if (loading.value || saving.value || studio.mutationBusy || confirmingRefresh) return;
  if (dirty.value) {
    confirmingRefresh = true;
    try {
      await ElMessageBox.confirm("刷新会丢弃尚未保存的修改，确定重新读取文件？", "刷新短语", {
        confirmButtonText: "刷新",
        cancelButtonText: "保留修改",
        type: "warning",
      });
    } catch {
      return;
    } finally {
      confirmingRefresh = false;
    }
  }
  await document.load();
}

async function savePhrases(shouldDeploy: boolean) {
  if (!canEdit.value || showEditor.value || showImportDialog.value) return;
  if (!dirty.value) {
    if (shouldDeploy) emit("deploy");
    return;
  }
  if (!entries.value.every(isValidPhrase)) {
    ElMessage.warning("短语或编码格式无效，请检查空内容、制表符、换行及权重");
    return;
  }
  if (await document.save()) {
    emit("saved");
    ElMessage.success(shouldDeploy ? "短语已保存，开始部署" : "短语已保存");
    if (shouldDeploy) emit("deploy");
  }
}

function startEdit(entry?: PhraseEntry) {
  if (!canEdit.value || showEditor.value) return;
  editingEntry.value = entry ?? null;
  editDraft.value = entry ? { ...entry } : { text: "", code: "", weight: 1 };
  showEditor.value = true;
}

// Wait for dialog focus restoration before scrolling to the exact row, including duplicates.
let updatedEntry: PhraseEntry | undefined;
async function revealUpdatedEntry() {
  const entry = updatedEntry;
  updatedEntry = undefined;
  if (!entry) return;
  if (!filteredEntries.value.includes(entry)) searchQuery.value = "";
  const index = filteredEntries.value.indexOf(entry);
  if (index < 0) return;
  phrasePage.value = Math.floor(index / phrasePageSize.value) + 1;
  await nextTick();
  phraseTable.value?.setCurrentRow(entry);
  await nextTick();
  phraseTable.value?.$el.querySelector("tr.current-row")?.scrollIntoView({ block: "nearest" });
}

function confirmEdit() {
  if (!canEdit.value || !showEditor.value || draftError.value) return;
  const index = editingEntry.value
    ? entries.value.indexOf(editingEntry.value)
    : entries.value.length;
  if (index < 0) {
    ElMessage.error("未找到要编辑的短语，请刷新后重试");
    return;
  }
  entries.value[index] = { ...editDraft.value };
  updatedEntry = entries.value[index];
  showEditor.value = false;
}

function handleEnter(event: KeyboardEvent, action: () => void) {
  if (event.isComposing || event.keyCode === 229 || event.repeat) return;
  event.preventDefault();
  action();
}

async function deleteEntry(entry: PhraseEntry) {
  if (!canEdit.value) return;
  try {
    await ElMessageBox.confirm(`确定删除短语「${entry.text}」？`, "删除确认", {
      confirmButtonText: "删除",
      cancelButtonText: "取消",
      type: "warning",
    });
  } catch {
    return;
  }
  if (!canEdit.value) return;
  const index = entries.value.indexOf(entry);
  if (index < 0) {
    ElMessage.error("未找到要删除的短语，请刷新后重试");
    return;
  }
  entries.value.splice(index, 1);
  ElMessage.success("短语已删除（记得保存）");
}

watch(
  importText,
  () => {
    importPreview.value = undefined;
    skipInvalid.value = false;
  },
  { flush: "sync" },
);

function parseImportText() {
  importPreview.value = previewPhraseImport(importText.value);
}

function selectImportLine(line: number) {
  const input = importInput.value?.textarea;
  if (!input) return;
  const text = input.value;
  let start = 0;
  for (let i = 1; i < line; i++) {
    start = text.indexOf("\n", start) + 1;
    if (!start) return;
  }
  const end = text.indexOf("\n", start);
  input.focus();
  input.setSelectionRange(start, end === -1 ? text.length : end);
  // WebView2 does not scroll a programmatic selection into view.
  const lineHeight = parseFloat(window.getComputedStyle(input).lineHeight);
  input.scrollTop = (line - 0.5) * lineHeight - input.clientHeight / 2;
  input.scrollLeft = 0;
}

function confirmImport(dedupe: boolean) {
  if (!canImport.value || !importPreview.value || !showImportDialog.value) return;
  const { entries: incoming, invalid } = importPreview.value;
  const before = entries.value.length;
  entries.value = importPhrases(entries.value, incoming, dedupe);
  const removed = before + incoming.length - entries.value.length;
  updatedEntry = dedupe
    ? entries.value.find((row) => row.text === incoming[0].text && row.code === incoming[0].code)
    : entries.value[before];
  importText.value = "";
  showImportDialog.value = false;
  const summary = [`已导入 ${incoming.length} 条短语`];
  if (removed) summary.push(`合并 ${removed} 条重复项`);
  if (invalid) summary.push(`跳过 ${invalid} 行`);
  if (dirty.value) summary.push("保存后写入文件");
  ElMessage.success(summary.join("，"));
}

async function copyAllAsTSV() {
  try {
    await navigator.clipboard.writeText(phrasesAsTsv(entries.value));
    ElMessage.success("已复制全部短语到剪贴板 (TSV 格式)");
  } catch {
    ElMessage.error("无法写入剪贴板，请检查剪贴板权限后重试");
  }
}

async function cleanDuplicatePhrases() {
  const source = entries.value;
  const duplicates = duplicateCount.value;
  if (!duplicates) {
    ElMessage.info("没有发现重复短语");
    return;
  }

  try {
    await ElMessageBox.confirm(
      `将移除 ${duplicates.toLocaleString()} 条重复短语。重复项按“短语 + 编码”判断，并保留权重最高的一条。清理后需要保存才会写入文件。`,
      "清理重复短语",
      { confirmButtonText: "清理", cancelButtonText: "取消", type: "warning" },
    );
  } catch {
    return;
  }

  if (!canEdit.value) return;
  if (source !== entries.value) {
    ElMessage.warning("短语列表已刷新，请重新确认要清理的重复项");
    return;
  }
  entries.value = dedupePhrases(source);
  ElMessage.success(`已清理 ${duplicates.toLocaleString()} 条重复短语，记得保存`);
}

onMounted(document.load);
useConfigReload(
  () => props.env,
  () => {
    if (!dirty.value && !loading.value && !showEditor.value && !showImportDialog.value)
      void document.load();
  },
);
onUnmounted(document.cancelLoad);

async function resetChanges() {
  if (!dirty.value || !canEdit.value) return;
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

useSaveShortcut(() => savePhrases(false));
</script>

<template>
  <div v-loading="loading || saving" class="phrases-studio-container studio-page-container">
    <div class="studio-page-actionbar">
      <div class="actionbar-meta">
        <el-button
          link
          :icon="FolderOpened"
          aria-label="打开短语所在目录"
          :title="phrasePath"
          @click="studio.openKnownPath('open_rime_user_dir')"
        >
          <code>custom_phrase.txt</code>
        </el-button>
        <span v-if="ready">{{ entries.length.toLocaleString() }} 条</span>
      </div>
      <div class="studio-page-header-actions">
        <el-button
          v-if="duplicateCount"
          type="warning"
          plain
          :disabled="!canEdit"
          :icon="MagicStick"
          @click="cleanDuplicatePhrases"
        >
          去重 ({{ duplicateCount }})
        </el-button>
        <el-button :disabled="!canEdit" :icon="Download" @click="showImportDialog = true">
          批量导入
        </el-button>
        <el-button type="primary" :disabled="!canEdit" :icon="Plus" @click="startEdit()">
          添加短语
        </el-button>
      </div>
    </div>
    <SettingsSaveBar
      :ready="ready"
      :dirty="dirty"
      :loading="loading"
      :saving="saving"
      :deploying="studio.deploying"
      :busy="studio.mutationBusy"
      :has-deployer="studio.hasDeployer"
      @save="savePhrases(false)"
      @deploy="savePhrases(true)"
      @reset="resetChanges"
      @retry="loadPhrases"
    />

    <section class="panel phrases-table-card" aria-label="短语列表">
      <div class="phrases-toolbar">
        <el-input
          v-model="searchQuery"
          class="search-box"
          placeholder="搜索短语或编码"
          aria-label="搜索短语或编码"
          :prefix-icon="Search"
          :disabled="!ready"
          clearable
        />
        <span v-if="searchQuery.trim()" class="match-text" role="status">
          匹配 {{ filteredEntries.length.toLocaleString() }} 条
        </span>
        <el-button
          class="copy-button"
          :icon="CopyDocument"
          :disabled="!ready || !entries.length || loading"
          title="按文件顺序复制全部短语，不受筛选和排序影响"
          @click="copyAllAsTSV"
        >
          复制全部 TSV
        </el-button>
        <el-button
          :icon="Refresh"
          :loading="loading"
          :disabled="saving || studio.mutationBusy"
          @click="loadPhrases"
        >
          刷新
        </el-button>
      </div>

      <div class="table-viewport">
        <el-table
          ref="phraseTable"
          :data="pagedEntries.items"
          stripe
          class="phrases-table"
          height="100%"
          highlight-current-row
          @sort-change="handleSortChange"
          @row-dblclick="startEdit"
        >
          <template #empty>
            <div v-if="!loading" class="phrase-empty">
              <span v-if="!ready" role="alert">未能读取短语文件，请检查文件后重新读取</span>
              <template v-else-if="!entries.length">
                <strong>还没有自定义短语</strong>
                <span>可以添加常用邮箱、地址或回复，并为它们设置简短的触发编码。</span>
                <el-button type="primary" :disabled="!canEdit" :icon="Plus" @click="startEdit()">
                  添加第一条短语
                </el-button>
              </template>
              <template v-else>
                <strong>没有匹配的短语或编码</strong>
                <el-button @click="searchQuery = ''">清空搜索</el-button>
              </template>
            </div>
          </template>
          <el-table-column label="#" width="64" align="center">
            <template #default="{ $index }: { $index: number }">
              <span class="index-num">
                {{ (pagedEntries.page - 1) * phrasePageSize + $index + 1 }}
              </span>
            </template>
          </el-table-column>

          <el-table-column label="短语内容" min-width="180" prop="text" sortable="custom">
            <template #default="{ row }: { row: PhraseEntry }">
              <span class="cell-phrase-text">{{ row.text }}</span>
            </template>
          </el-table-column>

          <el-table-column label="触发编码" width="150" prop="code" sortable="custom">
            <template #default="{ row }: { row: PhraseEntry }">
              <code v-if="row.code" class="cell-code-chip">{{ row.code }}</code>
              <span v-else>—</span>
            </template>
          </el-table-column>

          <el-table-column label="权重" width="126" align="center" prop="weight" sortable="custom">
            <template #default="{ row }: { row: PhraseEntry }">
              <span class="cell-weight-badge">{{ row.weight }}</span>
            </template>
          </el-table-column>
          <el-table-column label="操作" width="120" align="center">
            <template #default="{ row }: { row: PhraseEntry }">
              <div class="row-actions" @dblclick.stop>
                <el-button
                  link
                  type="primary"
                  :disabled="!canEdit"
                  :icon="EditPen"
                  title="编辑"
                  :aria-label="'编辑短语 ' + row.text"
                  @click="startEdit(row)"
                />
                <el-button
                  link
                  type="danger"
                  :disabled="!canEdit"
                  :icon="Delete"
                  title="删除"
                  :aria-label="'删除短语 ' + row.text"
                  @click="deleteEntry(row)"
                />
              </div>
            </template>
          </el-table-column>
        </el-table>
      </div>
      <div class="phrases-pagination">
        <span class="table-hint">双击编辑 · 排序不改变文件顺序</span>
        <el-pagination
          v-if="entries.length > pageSizes[0]"
          v-model:current-page="phrasePage"
          v-model:page-size="phrasePageSize"
          :page-sizes="pageSizes"
          :pager-count="5"
          :total="filteredEntries.length"
          layout="sizes, prev, pager, next"
          size="small"
        />
      </div>
    </section>

    <el-dialog
      v-model="showEditor"
      :title="editingEntry ? '编辑短语' : '添加短语'"
      width="440px"
      append-to-body
      :close-on-click-modal="false"
      @opened="phraseInput?.focus()"
      @closed="revealUpdatedEntry"
    >
      <el-form
        label-position="top"
        @submit.prevent
        @keydown.enter="handleEnter($event, confirmEdit)"
      >
        <el-form-item label="短语内容">
          <el-input
            ref="phraseInput"
            v-model="editDraft.text"
            placeholder="例如 user@example.com"
          />
        </el-form-item>
        <el-form-item label="触发编码">
          <el-input v-model="editDraft.code" placeholder="例如 yx，可留空" />
        </el-form-item>
        <el-form-item label="候选权重（数值越大越靠前）">
          <el-input-number v-model="editDraft.weight" :disabled-scientific="true" />
        </el-form-item>
        <div
          v-if="draftError && (editDraft.text || editingEntry)"
          class="phrase-error"
          role="alert"
        >
          {{ draftError }}
        </div>
      </el-form>
      <template #footer>
        <el-button @click="showEditor = false">取消</el-button>
        <el-button type="primary" :disabled="!canEdit || !!draftError" @click="confirmEdit">
          {{ editingEntry ? "完成编辑" : "添加短语" }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="showImportDialog"
      title="批量导入短语"
      width="590px"
      top="6vh"
      append-to-body
      :close-on-click-modal="false"
      @opened="importInput?.focus()"
      @closed="revealUpdatedEntry"
    >
      <p class="import-hint">
        每行一条，依次填写短语、编码、权重。用 Tab、逗号或空格分隔，省略权重时默认为 1。
      </p>
      <el-input
        ref="importInput"
        v-model="importText"
        type="textarea"
        wrap="off"
        :rows="6"
        class="import-input"
        aria-label="要导入的短语"
        placeholder="你好&#9;nh&#9;10&#10;感谢关注&#9;gxgz&#9;1"
        @keydown.ctrl.enter="handleEnter($event, parseImportText)"
      />
      <div v-if="importPreview" class="phrase-import-preview" role="status">
        <div class="import-counts">
          <strong>可导入 {{ importPreview.entries.length.toLocaleString() }} 条</strong>
          <span v-if="importPreview.ignored"
            >忽略 {{ importPreview.ignored }} 行注释、标记或空行</span
          >
          <span v-if="importPreview.invalid" class="phrase-error"
            >{{ importPreview.invalid }} 行格式有误</span
          >
        </div>
        <div v-if="importPreview.invalid" class="import-issues">
          <button
            v-for="issue in importPreview.issues"
            :key="issue.line"
            type="button"
            title="定位到此行"
            @click="selectImportLine(issue.line)"
          >
            第 {{ issue.line }} 行 · {{ issue.reason }}
          </button>
          <span v-if="importPreview.invalid > importPreview.issues.length"
            >仅展示前 {{ importPreview.issues.length }} 处问题</span
          >
          <el-checkbox v-if="importPreview.entries.length" v-model="skipInvalid">
            跳过 {{ importPreview.invalid }} 行错误，仅导入有效短语
          </el-checkbox>
        </div>
        <span v-if="parsedDuplicateCount && importPreview.entries.length">
          追加后共 {{ parsedDuplicateCount }} 条重复项。合并会为每组相同短语和编码保留最高权重。
        </span>
      </div>
      <template #footer>
        <el-button
          @click="
            showImportDialog = false;
            importText = '';
          "
          >取消</el-button
        >
        <el-button :disabled="!importText.trim()" title="Ctrl+Enter" @click="parseImportText"
          >解析预览</el-button
        >
        <el-button :disabled="!canImport" @click="confirmImport(false)">追加导入</el-button>
        <el-button type="primary" :disabled="!canImport" @click="confirmImport(true)">
          合并去重并导入
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.phrases-studio-container {
  display: flex;
  flex-direction: column;
  height: 100%;
  gap: 12px;
}

.actionbar-meta,
.phrases-toolbar,
.row-actions,
.import-counts {
  display: flex;
  align-items: center;
  gap: 10px;
}

.actionbar-meta code {
  font-family: var(--font-mono);
  font-size: 13px;
}

.studio-page-header-actions .el-button,
.phrases-toolbar .el-button,
.row-actions .el-button {
  margin-left: 0;
}

.phrases-table-card {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 280px;
  padding: 0;
  overflow: hidden;
}

.phrases-toolbar {
  flex-wrap: wrap;
  margin: 0;
  padding: 10px 14px;
  border-bottom: 1px solid var(--color-line-soft);
}

.search-box {
  flex: 1;
  min-width: 170px;
  max-width: 380px;
}

.phrases-toolbar .copy-button {
  margin-left: auto;
}

.match-text,
.table-hint {
  font-size: 12px;
  color: var(--color-muted);
}

.table-viewport {
  flex: 1;
  min-height: 0;
}

.phrases-table {
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}

.phrases-table :deep(tr.el-table__row:hover) {
  transform: none;
}

.index-num {
  font-size: 12px;
  color: var(--ink-500);
}

.cell-phrase-text,
.cell-code-chip {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.cell-phrase-text {
  font-weight: 550;
  color: var(--ink-900);
}

.cell-code-chip {
  font-size: 12px;
  font-family: var(--font-mono);
  background: var(--color-surface-soft);
  padding: 2px 6px;
  border-radius: 4px;
  color: var(--ink-800);
  border: 1px solid var(--color-line-soft);
}

.cell-weight-badge {
  font-size: 12px;
  font-family: var(--font-mono);
  color: var(--ink-600);
}

.row-actions {
  justify-content: center;
}

.row-actions .el-button {
  width: 28px;
  height: 26px;
  box-shadow: none;
}

.phrase-empty {
  display: grid;
  justify-items: center;
  gap: 10px;
  line-height: 1.5;
}

.phrase-empty strong {
  font-size: 15px;
  color: var(--ink-800);
}

.phrases-pagination {
  padding: 8px 14px;
  display: flex;
  justify-content: space-between;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  background: var(--color-surface-soft);
  border-top: 1px solid var(--color-line-soft);
}

.import-hint {
  margin: 0 0 10px;
  line-height: 1.6;
}

.import-input :deep(textarea) {
  font-family: var(--font-mono);
  white-space: pre;
  line-height: 1.5;
}

.phrase-import-preview,
.import-issues {
  display: grid;
  gap: 6px;
  color: var(--ink-600);
  font-size: 13px;
}

.phrase-import-preview {
  margin-top: 12px;
  padding: 10px 12px;
  background: var(--color-surface-soft);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-sm);
}

.import-counts {
  flex-wrap: wrap;
}

.import-counts strong {
  color: var(--ink-900);
}

.phrase-error {
  color: color-mix(in srgb, var(--red-500) 65%, var(--ink-900));
  font-size: 13px;
}

.import-issues button {
  background: none;
  border: 0;
  padding: 0;
  font: inherit;
  color: var(--ink-800);
  text-align: left;
  cursor: pointer;
}

.import-issues button:hover,
.import-issues button:focus-visible {
  text-decoration: underline;
}
</style>
