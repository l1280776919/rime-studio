<script setup lang="ts">
import { computed, defineAsyncComponent, onDeactivated, ref } from "vue";
import { ArrowRight, Clock, Collection, Files, Refresh } from "@element-plus/icons-vue";
import { useStudioStore } from "../../stores/studio";
import { formatBytes, formatTime } from "../../utils";

const OverviewDetails = defineAsyncComponent(() => import("./OverviewDetails.vue"));
const studio = useStudioStore();
const files = computed(() => studio.env?.custom_files.filter((file) => file.exists) ?? []);
const dictionaries = computed(() => studio.env?.user_dicts ?? []);
const latest = computed(() => studio.backups[0]?.modified);
const showDetails = ref(false);
const detailsMounted = ref(false);
const tab = ref<"files" | "userdb" | "backups">("files");

function inspect(section: typeof tab.value) {
  detailsMounted.value = true;
  tab.value = section;
  showDetails.value = true;
}
onDeactivated(() => {
  showDetails.value = false;
});
</script>

<template>
  <section v-if="studio.env" class="data-strip panel" aria-label="配置与数据">
    <button type="button" class="entry" @click="inspect('files')">
      <el-icon><Files /></el-icon>
      <span>
        <strong>配置文件</strong>
        <small>已找到 {{ files.length }} / {{ studio.env.custom_files.length }} 个常用文件</small>
      </span>
      <el-icon class="arrow"><ArrowRight /></el-icon>
    </button>
    <div class="sync">
      <button type="button" class="entry" @click="inspect('userdb')">
        <el-icon><Collection /></el-icon>
        <span>
          <strong>用户词库</strong>
          <small
            >{{ dictionaries.length }} 个词库 ·
            {{ formatBytes(dictionaries.reduce((sum, item) => sum + item.size_bytes, 0)) }}</small
          >
        </span>
        <el-icon class="arrow"><ArrowRight /></el-icon>
      </button>
      <el-button
        size="small"
        :icon="Refresh"
        :disabled="studio.mutationBusy || !studio.hasDeployer"
        :loading="studio.syncing"
        @click="studio.syncUserdb"
        >立即同步</el-button
      >
    </div>
    <button type="button" class="entry" @click="inspect('backups')">
      <el-icon><Clock /></el-icon>
      <span>
        <strong
          >配置备份{{
            studio.backups.length && !studio.backupError ? " · " + studio.backups.length : ""
          }}</strong
        >
        <small>{{
          studio.backupError
            ? "读取失败，点击查看"
            : studio.loadingBackups
              ? "正在读取…"
              : latest
                ? "最近 " + formatTime(latest)
                : studio.backups.length
                  ? "查看备份记录"
                  : "暂无备份"
        }}</small>
      </span>
      <el-icon class="arrow"><ArrowRight /></el-icon>
    </button>
    <OverviewDetails v-if="detailsMounted" v-model="showDetails" v-model:tab="tab" />
  </section>
</template>

<style scoped>
.data-strip {
  display: grid;
  grid-template-columns: 1fr 1.35fr 1.06fr;
  padding: 10px 6px;
}
.sync,
.entry {
  display: flex;
  align-items: center;
  min-width: 0;
}
.entry {
  flex: 1;
  gap: 13px;
  margin-inline: 6px;
  padding: 8px clamp(8px, 1vw, 16px);
  color: var(--ink-800);
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  text-align: left;
}
.entry:hover {
  background: var(--color-surface-soft);
}
.entry > span {
  display: grid;
  gap: 2px;
  min-width: 0;
}
.entry strong {
  font-size: 14px;
  font-weight: 600;
}
.entry small {
  color: var(--ink-500);
  font-size: 12px;
}
.entry :is(small, strong) {
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
}
.entry .el-icon {
  color: var(--accent-readable);
  font-size: 21px;
}
.entry .arrow {
  margin-left: auto;
  font-size: 13px;
  color: var(--ink-400);
}
.entry:hover .arrow {
  color: var(--accent-readable);
}
.sync {
  padding-right: clamp(12px, 1.8vw, 26px);
  border-inline: 1px solid var(--color-line-soft);
}
.sync .el-button {
  height: 28px;
  font-size: 12px;
}
@media (max-height: 700px) {
  .data-strip {
    padding-block: 5px;
  }
  .entry {
    padding-block: 6px;
  }
}
</style>
