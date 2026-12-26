<script setup lang="ts">
import { pages, type PageKey } from "../../navigation";
defineProps<{
  drafts: PageKey[];
  status: string;
  isBusy: boolean;
  elapsedSeconds: number;
  deploying: boolean;
  pendingDeploy: boolean;
  hasDeployer: boolean;
  scanned: boolean;
  scanError: string;
}>();

defineEmits<{ cancelDeploy: []; refresh: []; navigate: [page: PageKey] }>();
function formatElapsed(seconds: number) {
  return seconds < 60 ? `${seconds} 秒` : `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`;
}
</script>

<template>
  <footer class="statusbar">
    <div class="status-left">
      <span class="status-text" role="status" aria-live="polite" :title="status">{{ status }}</span>
      <span v-if="isBusy && elapsedSeconds" class="elapsed">{{
        formatElapsed(elapsedSeconds)
      }}</span>
      <el-button v-if="deploying" link type="danger" size="small" @click="$emit('cancelDeploy')">
        取消部署
      </el-button>
    </div>
    <el-dropdown
      v-if="drafts.length"
      trigger="click"
      @command="(page: PageKey) => $emit('navigate', page)"
    >
      <button type="button" class="drafts" title="查看未保存修改的页面">
        {{ drafts.length }} 页未保存
      </button>
      <template #dropdown>
        <el-dropdown-menu>
          <el-dropdown-item v-for="key in drafts" :key="key" :command="key">{{
            pages[key].label
          }}</el-dropdown-item>
        </el-dropdown-menu>
      </template>
    </el-dropdown>
    <span v-if="pendingDeploy && !deploying" class="pending">已保存，待部署</span>
    <button
      v-if="scanError"
      class="retry"
      :disabled="isBusy"
      :title="scanError"
      @click="$emit('refresh')"
    >
      扫描失败 · 重试
    </button>
    <span
      v-else-if="scanned"
      class="engine-status"
      :class="{ found: hasDeployer }"
      :title="
        hasDeployer
          ? '已找到部署工具，实际效果请通过输入验证确认'
          : '请在概览中安装小狼毫或指定路径'
      "
    >
      {{ hasDeployer ? "已检测到小狼毫" : "未检测到小狼毫" }}
    </span>
  </footer>
</template>

<style scoped>
.drafts {
  color: var(--ink-800);
  background: color-mix(in srgb, var(--amber-500) 14%, var(--color-surface));
  padding: 2px 8px;
  border-radius: 4px;
  border: 0;
  font-size: 12px;
}
.drafts:hover {
  text-decoration: underline;
}
.statusbar,
.status-left,
.pending,
.engine-status {
  display: flex;
  align-items: center;
  gap: 8px;
}
.statusbar {
  flex: none;
  min-height: 32px;
  gap: 18px;
  margin: 6px calc(-1 * var(--workspace-gap)) 0;
  padding-inline: var(--workspace-gap);
  color: var(--ink-500);
  font-size: 12px;
  white-space: nowrap;
  border-top: 1px solid var(--color-line-soft);
  background: var(--color-surface);
}
.status-left {
  flex: 1;
  min-width: 0;
}
.status-text {
  overflow: hidden;
  text-overflow: ellipsis;
}
.elapsed {
  font-variant-numeric: tabular-nums;
}
.engine-status::before,
.pending::before {
  content: "";
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--ink-400);
}
.found::before {
  background: var(--emerald-500);
}
.pending {
  color: var(--ink-800);
}
.pending::before {
  background: var(--amber-500);
}
.retry {
  border: none;
  background: none;
  color: var(--accent-readable);
}
</style>
