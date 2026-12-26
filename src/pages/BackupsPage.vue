<script setup lang="ts">
import MigrationAssistant from "../components/backups/MigrationAssistant.vue";
import { computed, onDeactivated, ref, shallowRef, useTemplateRef, watch } from "vue";
import {
  Clock,
  Delete,
  Document,
  FolderOpened,
  Open,
  Plus,
  Refresh,
  RefreshLeft,
  Search,
  View,
} from "@element-plus/icons-vue";
import { backupLabel, backupKindLabel, backupKindType, formatTime } from "../utils";
import type { BackupEntry, ConfigPreview } from "../types";
import { useStudioStore } from "../stores/studio";

const props = defineProps<{
  backups: BackupEntry[];
  backingUp: boolean;
  restoringBackup?: string;
  deletingBackup?: string;
}>();

const emit = defineEmits<{
  createBackup: [];
  openBackup: [backup: BackupEntry];
  restoreBackup: [backup: BackupEntry];
  deleteBackup: [backup: BackupEntry];
}>();

const activeFilter = ref<"all" | "manual" | "auto">("all");
const search = ref("");
const page = ref(1);
const pageSize = 20;
const latestBackup = computed(() => props.backups[0]);
const totalFiles = computed(() => props.backups.reduce((total, backup) => total + backup.files, 0));
const manualCount = computed(
  () => props.backups.filter((backup) => backup.kind === "manual").length,
);
const autoCount = computed(() => props.backups.length - manualCount.value);
const studio = useStudioStore();
const showPreview = ref(false);
const previewingBackup = ref<string>();
const backupPreview = shallowRef<ConfigPreview>();
const previewName = ref("");
const fileIndex = ref(0);
const diffPage = ref(1);
const linesPerPage = 80;
const diffPane = useTemplateRef("diffPane");
const timeline = useTemplateRef("timeline");
const currentFile = computed(() => backupPreview.value?.files[fileIndex.value]);
const diffLines = computed(() => {
  const start = (diffPage.value - 1) * linesPerPage;
  return currentFile.value?.diff_lines.slice(start, start + linesPerPage) ?? [];
});
watch(fileIndex, () => {
  diffPage.value = 1;
});
watch([fileIndex, diffPage], () => diffPane.value?.scrollTo(0, 0), { flush: "post" });
watch([page, activeFilter, search], () => timeline.value?.scrollTo(0, 0), { flush: "post" });

let previewVersion = 0;
async function previewBackup(backup: BackupEntry) {
  const version = ++previewVersion;
  previewingBackup.value = backup.name;
  const preview = await studio.previewBackupEntry(backup);
  if (version !== previewVersion) return;
  previewingBackup.value = undefined;
  if (!preview) return;
  backupPreview.value = preview;
  previewName.value = backup.note || backupLabel(backup);
  fileIndex.value = Math.max(
    0,
    preview.files.findIndex((file) => file.changed),
  );
  diffPage.value = 1;
  showPreview.value = true;
}

watch(
  showPreview,
  (visible) => {
    if (!visible) {
      ++previewVersion;
      previewingBackup.value = undefined;
    }
  },
  { flush: "sync" },
);
onDeactivated(() => {
  ++previewVersion;
  previewingBackup.value = undefined;
  showPreview.value = false;
});

const indexedBackups = computed(() =>
  props.backups.map((backup) => {
    const time = formatTime(backup.modified);
    return {
      backup,
      time,
      label: backupLabel(backup),
      index: [
        backup.name,
        backup.note,
        time,
        time.replaceAll("/", "-"),
        backupKindLabel(backup.kind),
      ]
        .join("\n")
        .toLowerCase(),
    };
  }),
);
const matches = computed(() => {
  const query = search.value.toLowerCase().trim();
  return indexedBackups.value.filter(
    ({ backup, index }) =>
      (activeFilter.value === "all" ||
        (activeFilter.value === "manual") === (backup.kind === "manual")) &&
      index.includes(query),
  );
});
watch([activeFilter, search], () => {
  page.value = 1;
});
watch(
  () => matches.value.length,
  (length) => {
    page.value = Math.min(page.value, Math.max(1, Math.ceil(length / pageSize)));
  },
);
const visibleBackups = computed(() =>
  matches.value.slice((page.value - 1) * pageSize, page.value * pageSize),
);
function clearFilter() {
  activeFilter.value = "all";
  search.value = "";
}

function diffLineClass(line: string) {
  if (line.startsWith("+ ")) return "added";
  if (line.startsWith("- ")) return "removed";
  return "";
}
</script>

<template>
  <div class="backups-vault-container studio-page-container">
    <div class="studio-page-actionbar">
      <div class="actionbar-meta">
        <strong>{{ backups.length.toLocaleString() }} 份备份</strong>
        <span v-if="latestBackup">最近一次 {{ formatTime(latestBackup.modified) }}</span>
        <span v-if="backups.length">共 {{ totalFiles.toLocaleString() }} 个文件</span>
      </div>
      <div class="studio-page-header-actions">
        <MigrationAssistant />
        <el-button
          type="primary"
          :icon="Plus"
          :disabled="studio.mutationBusy"
          :loading="backingUp"
          @click="emit('createBackup')"
          >创建备份</el-button
        >
      </div>
    </div>

    <div class="vault-main-card panel">
      <div class="vault-toolbar">
        <el-segmented
          v-model="activeFilter"
          aria-label="备份类型"
          :options="[
            { label: `全部 (${backups.length})`, value: 'all' },
            { label: `手动 (${manualCount})`, value: 'manual' },
            { label: `自动 (${autoCount})`, value: 'auto' },
          ]"
        />
        <el-input
          v-model="search"
          class="search"
          clearable
          :prefix-icon="Search"
          aria-label="搜索备份"
          placeholder="搜索备注、日期或备份名称"
          @keydown.esc="search = ''"
        />
        <el-button
          :icon="Refresh"
          :loading="studio.loadingBackups"
          :disabled="studio.mutationBusy"
          @click="studio.loadBackups"
          >刷新</el-button
        >
      </div>
      <el-alert
        v-if="studio.backupError"
        :closable="false"
        show-icon
        type="warning"
        :title="backups.length ? '无法刷新，当前显示上次的列表' : '无法读取备份列表'"
        :description="studio.backupError"
      />

      <el-skeleton v-if="studio.loadingBackups && !backups.length" animated :rows="6" />
      <div v-else-if="!backups.length && !studio.backupError" class="vault-empty">
        <el-icon :size="36"><FolderOpened /></el-icon>
        <strong>还没有配置备份</strong>
        <p>备份包含配置、词库、短语、输入方案和 Lua。用户词库请单独同步。</p>
        <el-button
          type="primary"
          :icon="Plus"
          :loading="backingUp"
          :disabled="studio.mutationBusy"
          @click="emit('createBackup')"
          >创建第一份备份</el-button
        >
      </div>
      <div v-else-if="backups.length && !matches.length" class="vault-empty">
        <strong>没有匹配的备份</strong>
        <el-button @click="clearFilter">清除筛选</el-button>
      </div>
      <div
        v-else-if="matches.length"
        ref="timeline"
        class="vault-timeline-list"
        aria-label="备份记录"
      >
        <article
          v-for="{ backup, time, label } in visibleBackups"
          :key="backup.path"
          class="timeline-card"
        >
          <div class="card-lead">
            <div class="card-badge-row">
              <el-tag size="small" :type="backupKindType(backup.kind)" effect="light">{{
                backupKindLabel(backup.kind)
              }}</el-tag>
              <strong class="card-name" :title="backup.note || backup.name">{{
                backup.note || label
              }}</strong>
            </div>
            <div class="card-meta-line">
              <span
                ><el-icon><Clock /></el-icon>{{ time }}</span
              >
              <span :title="backup.scope"
                ><el-icon><Document /></el-icon>{{ backup.files }} 个文件</span
              >
              <code v-if="backup.note" :title="backup.name">{{ label }}</code>
            </div>
          </div>
          <div class="card-actions">
            <el-button
              size="small"
              :icon="View"
              :loading="previewingBackup === backup.name"
              :disabled="studio.mutationBusy"
              @click="previewBackup(backup)"
              >对比差异</el-button
            >
            <el-button size="small" :icon="Open" @click="emit('openBackup', backup)"
              >打开目录</el-button
            >
            <el-button
              size="small"
              :icon="RefreshLeft"
              :disabled="studio.mutationBusy || !!studio.backupError"
              :loading="restoringBackup === backup.name"
              @click="emit('restoreBackup', backup)"
              >恢复</el-button
            >
            <el-button
              type="danger"
              text
              :icon="Delete"
              :loading="deletingBackup === backup.name"
              :disabled="studio.mutationBusy || !!studio.backupError"
              title="删除此备份"
              :aria-label="'删除备份 ' + (backup.note || label)"
              @click="emit('deleteBackup', backup)"
            />
          </div>
        </article>
      </div>
      <footer v-if="backups.length" class="vault-footer">
        <span role="status"
          >{{ matches.length }} 份匹配 · 自动备份保留最近 30
          份，手动备份由你管理。恢复前会自动备份。</span
        >
        <el-pagination
          v-if="matches.length > pageSize"
          v-model:current-page="page"
          :total="matches.length"
          :page-size="pageSize"
          :pager-count="5"
          layout="prev, pager, next"
          size="small"
        />
      </footer>
    </div>

    <el-dialog
      v-model="showPreview"
      title="备份差异"
      width="min(800px, 92vw)"
      top="5vh"
      append-to-body
      destroy-on-close
      @closed="!showPreview && (backupPreview = undefined)"
    >
      <p class="preview-name" :title="previewName">{{ previewName }}</p>
      <template v-if="backupPreview && currentFile">
        <div class="preview-tools">
          <el-select v-model="fileIndex" filterable aria-label="选择对比文件">
            <el-option
              v-for="(file, index) in backupPreview.files"
              :key="file.path"
              :label="(file.changed ? '有差异 · ' : '相同 · ') + file.name"
              :value="index"
            />
          </el-select>
          <span>恢复后将移除 <b class="removed">−</b> 行，写入 <b class="added">+</b> 行</span>
        </div>
        <pre v-if="currentFile.changed" ref="diffPane" class="diff-pre"><span
          v-for="(line, idx) in diffLines"
          :key="idx"
          :class="diffLineClass(line)"
        >{{ line }}</span></pre>
        <el-empty v-else description="当前文件与备份内容相同" :image-size="64" />
        <el-pagination
          v-if="currentFile.diff_lines.length > linesPerPage"
          v-model:current-page="diffPage"
          :total="currentFile.diff_lines.length"
          :page-size="linesPerPage"
          layout="total, prev, pager, next"
        />
      </template>
      <el-empty v-else description="该备份中没有可对比的文件" :image-size="64" />
    </el-dialog>
  </div>
</template>

<style scoped>
.backups-vault-container {
  height: 100%;
  min-height: 360px;
  gap: 14px;
  font-variant-numeric: tabular-nums;
}
.actionbar-meta,
.vault-toolbar,
.card-actions,
.vault-footer,
.preview-tools,
.card-badge-row,
.card-meta-line,
.card-meta-line span {
  display: flex;
  gap: 10px;
  align-items: center;
}
.actionbar-meta strong {
  font-size: 15px;
  font-weight: 650;
  color: var(--ink-900);
}
.studio-page-header-actions .el-button,
.card-actions .el-button {
  margin-left: 0;
}
.vault-main-card {
  flex: 1;
  min-height: 240px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.vault-toolbar,
.vault-footer {
  padding: 12px 16px;
  flex-wrap: wrap;
}
.vault-toolbar {
  border-bottom: 1px solid var(--color-line-soft);
}
.search {
  margin-left: auto;
  max-width: 320px;
  flex: 1;
  min-width: 190px;
}
.vault-empty {
  flex: 1;
  display: grid;
  justify-items: center;
  align-content: center;
  padding: 22px;
  color: var(--ink-600);
  gap: 12px;
}
.vault-empty p {
  margin: 0;
}
.vault-timeline-list {
  flex: 1;
  overflow-y: auto;
  scrollbar-width: thin;
}
.timeline-card {
  padding: 13px 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  border-bottom: 1px solid var(--color-line-soft);
}
.timeline-card:hover,
.timeline-card:focus-within {
  background: var(--color-surface-soft);
}
.card-lead {
  min-width: 0;
}
.card-name,
.preview-name,
.card-meta-line code {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.card-name {
  font-size: 14px;
  font-weight: 600;
  color: var(--ink-900);
}
.card-actions {
  flex: none;
  gap: 6px;
}
.card-actions .el-button.is-text {
  padding-inline: 7px;
}
.card-meta-line,
.vault-footer,
.preview-tools span {
  color: var(--ink-500);
  font-size: 12px;
}
.card-meta-line {
  margin-top: 6px;
  gap: 16px;
}
.card-meta-line span {
  flex: none;
  gap: 5px;
}
.vault-footer {
  justify-content: space-between;
  border-top: 1px solid var(--color-line-soft);
}
.preview-tools .el-select {
  flex: 1;
  min-width: 0;
}
.preview-name {
  margin: 0 0 12px;
}
.diff-pre {
  background: var(--color-surface-soft);
  font: 13px/1.7 var(--font-mono);
  max-height: 52vh;
  overflow: auto;
  border: 1px solid var(--color-line-soft);
  border-radius: var(--radius-sm);
}
.diff-pre span {
  display: block;
  padding-inline: 12px;
  width: max-content;
  min-width: 100%;
}
.added {
  color: var(--ink-900);
  background: color-mix(in srgb, var(--emerald-500) 17%, transparent);
}
.removed {
  color: var(--ink-900);
  background: color-mix(in srgb, var(--el-color-danger) 17%, transparent);
}
</style>
