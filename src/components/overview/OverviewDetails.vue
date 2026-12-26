<script setup lang="ts">
import { onBeforeUnmount, reactive, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import { FolderOpened, Refresh, Setting } from "@element-plus/icons-vue";
import { api } from "../../api";
import { useStudioStore } from "../../stores/studio";
import { useSnapshotEntries } from "../../composables/useSnapshotEntries";
import type { RimeSyncConfig } from "../../types";
import { backupKindLabel, backupLabel, formatBytes, formatTime } from "../../utils";
import { formatInvokeError } from "../../utils/error";

const visible = defineModel<boolean>({ required: true });
const tab = defineModel<"files" | "userdb" | "backups">("tab", { required: true });
const studio = useStudioStore();
const router = useRouter();
const sync = ref<RimeSyncConfig>();
const loading = ref(false);
const loadError = ref("");
const editing = ref(false);
const saving = ref(false);
const form = reactive({ id: "", directory: "" });
const {
  filename,
  entries,
  query,
  page,
  pageSize,
  total,
  loading: reading,
  error,
  open,
  close,
  search,
  load,
} = useSnapshotEntries();
let version = 0;

async function loadSync() {
  if (editing.value || tab.value !== "userdb" || !visible.value) return;
  const request = ++version;
  loading.value = true;
  loadError.value = "";
  try {
    const result = await api.getSyncConfig();
    if (request === version) sync.value = result;
  } catch (reason) {
    if (request !== version) return;
    sync.value = undefined;
    loadError.value = formatInvokeError(reason);
  } finally {
    if (request === version) loading.value = false;
  }
}

watch(
  [visible, tab],
  () => {
    ++version;
    close();
    sync.value = undefined;
    editing.value = false;
    void loadSync();
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  ++version;
});

function editSync() {
  if (!sync.value) return;
  form.id = sync.value.installation_id;
  form.directory = sync.value.sync_dir ?? "";
  editing.value = true;
}

async function saveSync() {
  if (saving.value || studio.mutationBusy || !form.id.trim()) return;
  saving.value = true;
  try {
    // 空字符串明确清除自定义路径。省略 syncDir 会让后端保留原值。
    await studio.runSettingsWrite(() => api.saveSyncConfig(form.id.trim(), form.directory.trim()));
    editing.value = false;
    ElMessage.success("同步设置已保存");
    await Promise.all([loadSync(), studio.loadBackups()]);
  } catch (reason) {
    ElMessage.error(formatInvokeError(reason));
  } finally {
    saving.value = false;
  }
}

async function runSync() {
  if (await studio.syncUserdb()) await loadSync();
}

function submitSearch(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229 || event.repeat) return;
  event.preventDefault();
  void load(1);
}

async function showBackups() {
  visible.value = false;
  await router.push({ name: "backups" });
}
</script>

<template>
  <el-drawer
    v-model="visible"
    title="配置与数据"
    size="min(660px, 90vw)"
    append-to-body
    destroy-on-close
  >
    <div class="details">
      <el-segmented
        v-model="tab"
        aria-label="配置与数据分类"
        :options="[
          { label: '配置文件', value: 'files' },
          { label: '用户词库与同步', value: 'userdb' },
          { label: '配置备份', value: 'backups' },
        ]"
      />

      <template v-if="tab === 'files'">
        <div class="row">
          <span class="path">{{ studio.env?.user_dir }}</span>
          <el-button
            :icon="FolderOpened"
            size="small"
            @click="studio.openKnownPath('open_rime_user_dir')"
            >打开目录</el-button
          >
        </div>
        <el-table :data="studio.env?.custom_files ?? []" stripe>
          <el-table-column label="文件名称" prop="name" min-width="210" show-overflow-tooltip />
          <el-table-column label="状态" width="105">
            <template #default="{ row }"
              ><el-tag :type="row.exists ? 'success' : 'info'" size="small">{{
                row.exists ? "已找到" : "未生成"
              }}</el-tag></template
            >
          </el-table-column>
          <el-table-column label="大小" width="108" align="right">
            <template #default="{ row }">{{ formatBytes(row.size) }}</template>
          </el-table-column>
          <el-table-column label="修改时间" width="155">
            <template #default="{ row }">{{ formatTime(row.modified) }}</template>
          </el-table-column>
        </el-table>
        <small>不同输入方案使用的文件不同，未生成的文件不一定需要补齐。</small>
      </template>

      <template v-else-if="tab === 'userdb'">
        <div class="row">
          <strong>本机用户词库</strong>
          <div class="actions">
            <el-button
              size="small"
              :icon="Setting"
              :disabled="loading || !sync || studio.mutationBusy"
              @click="editSync"
              >同步设置</el-button
            >
            <el-button
              size="small"
              type="primary"
              :disabled="studio.mutationBusy || !studio.hasDeployer || loading"
              :loading="studio.syncing"
              @click="runSync"
              >立即同步</el-button
            >
          </div>
        </div>
        <el-table
          :data="studio.env?.user_dicts ?? []"
          stripe
          max-height="220"
          empty-text="尚未找到用户词库"
        >
          <el-table-column label="名称" prop="name" min-width="180" show-overflow-tooltip />
          <el-table-column label="大小" width="110" align="right"
            ><template #default="{ row }">{{
              formatBytes(row.size_bytes)
            }}</template></el-table-column
          >
          <el-table-column label="修改时间" width="160"
            ><template #default="{ row }">{{ formatTime(row.modified) }}</template></el-table-column
          >
        </el-table>
        <div class="row">
          <strong>同步快照</strong>
          <div class="actions">
            <el-button
              size="small"
              :loading="loading"
              :disabled="studio.mutationBusy"
              :icon="Refresh"
              @click="loadSync"
              >刷新</el-button
            >
            <el-button
              size="small"
              :icon="FolderOpened"
              :disabled="!sync"
              @click="studio.openKnownPath('open_sync_dir')"
              >打开同步目录</el-button
            >
          </div>
        </div>
        <el-alert v-if="loadError" :title="loadError" type="error" :closable="false" />
        <template v-else>
          <span v-if="sync" class="path"
            >{{ sync.resolved_sync_dir }} · {{ sync.installation_id }}</span
          >
          <el-table
            v-loading="loading"
            :data="sync?.snapshot_files ?? []"
            stripe
            empty-text="还没有快照，可点击「立即同步」生成"
          >
            <el-table-column label="快照文件" prop="name" min-width="160" show-overflow-tooltip />
            <el-table-column label="词条数" width="100" align="right"
              ><template #default="{ row }">{{
                row.entry_count.toLocaleString()
              }}</template></el-table-column
            >
            <el-table-column label="修改时间" width="155"
              ><template #default="{ row }">{{
                formatTime(row.modified)
              }}</template></el-table-column
            >
            <el-table-column label="操作" width="94"
              ><template #default="{ row }">
                <el-button
                  link
                  type="primary"
                  :disabled="loading || studio.syncing"
                  @click="open(row.name)"
                  >查看词条</el-button
                >
              </template></el-table-column
            >
          </el-table>
          <small>快照仅包含上次同步时的词条。配置备份不包含用户词库。</small>
        </template>
      </template>

      <template v-else>
        <div class="row">
          <strong>最近备份</strong>
          <div class="actions">
            <el-button size="small" @click="showBackups">查看全部</el-button>
            <el-button
              size="small"
              type="primary"
              :loading="studio.backingUp"
              :disabled="studio.mutationBusy"
              @click="studio.createManualBackup"
              >创建备份</el-button
            >
          </div>
        </div>
        <el-alert
          v-if="studio.backupError"
          type="warning"
          :closable="false"
          :title="studio.backupError"
        />
        <el-empty v-else-if="!studio.backups.length" description="暂无配置备份" :image-size="72" />
        <div v-for="item in studio.backups.slice(0, 10)" :key="item.path" class="row backup">
          <div>
            <strong>{{ item.note || backupLabel(item) }}</strong>
            <small
              >{{ backupKindLabel(item.kind) }} · {{ formatTime(item.modified) }} ·
              {{ item.files }} 个文件</small
            >
          </div>
          <div class="actions">
            <el-button size="small" @click="studio.openBackupDir(item)">打开</el-button>
            <el-button
              size="small"
              :loading="studio.restoringBackup === item.name"
              :disabled="studio.mutationBusy"
              @click="studio.restoreBackup(item)"
              >恢复</el-button
            >
          </div>
        </div>
      </template>
    </div>
  </el-drawer>

  <el-dialog
    v-model="editing"
    title="同步设置"
    width="480px"
    append-to-body
    :close-on-click-modal="false"
    :close-on-press-escape="!saving"
    :show-close="!saving"
  >
    <el-form label-position="top" :disabled="saving" @submit.prevent="saveSync">
      <el-form-item label="设备标识" :error="form.id.trim() ? '' : '请输入设备标识'">
        <el-input v-model="form.id" placeholder="例如 win11-laptop" />
      </el-form-item>
      <el-form-item label="同步目录">
        <el-input
          v-model="form.directory"
          clearable
          placeholder="留空使用 Rime 用户目录下的 sync 文件夹"
        />
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button :disabled="saving" @click="editing = false">取消</el-button>
      <el-button
        type="primary"
        :disabled="!form.id.trim() || studio.mutationBusy"
        :loading="saving"
        @click="saveSync"
        >保存设置</el-button
      >
    </template>
  </el-dialog>

  <el-dialog
    :model-value="!!filename"
    title="快照词条"
    width="680px"
    top="6vh"
    append-to-body
    destroy-on-close
    @update:model-value="close"
  >
    <div class="row">
      <el-input
        class="search"
        :model-value="query"
        clearable
        aria-label="搜索编码或词条"
        placeholder="搜索编码或词条"
        @input="search"
        @keydown.enter="submitSearch"
      />
      <span>{{ reading ? "读取中…" : "共 " + total.toLocaleString() + " 个词条" }}</span>
    </div>
    <p class="path">{{ filename }}</p>
    <div v-if="error" class="row" role="alert">
      <span>{{ error }}</span>
      <el-button size="small" @click="load()">重试</el-button>
    </div>
    <el-table
      v-else
      v-loading="reading"
      :data="entries"
      stripe
      max-height="50vh"
      empty-text="没有匹配的词条"
    >
      <el-table-column label="词条" prop="word" min-width="190" show-overflow-tooltip />
      <el-table-column label="编码" prop="code" min-width="170" show-overflow-tooltip />
      <el-table-column label="词频" prop="count" width="110" align="right" />
    </el-table>
    <template #footer>
      <el-pagination
        v-if="total > pageSize"
        :current-page="page"
        :disabled="reading"
        :page-size="pageSize"
        :total="total"
        layout="prev, pager, next"
        @update:current-page="load"
      />
    </template>
  </el-dialog>
</template>

<style scoped>
.details {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
}
.row,
.actions {
  display: flex;
  align-items: center;
  gap: 10px;
}
.row {
  justify-content: space-between;
}
.actions {
  flex-shrink: 0;
}
.actions .el-button {
  margin-left: 0;
}
.path,
.backup strong {
  font-size: 13px;
  overflow-wrap: anywhere;
}
.path,
small {
  display: block;
  color: var(--ink-500);
}
.path {
  font-family: var(--font-mono);
}
.backup {
  border-bottom: 1px solid var(--color-line-soft);
  padding-bottom: 12px;
}
.search {
  max-width: 300px;
}
</style>
