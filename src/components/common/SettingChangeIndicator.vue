<script setup lang="ts">
import { RefreshLeft } from "@element-plus/icons-vue";
defineProps<{ title: string; disabled: boolean }>();
defineEmits<{ reset: [] }>();
</script>

<template>
  <button
    type="button"
    class="change-indicator"
    :disabled="disabled"
    :aria-label="'撤销' + title"
    :title="'仅撤销「' + title + '」的修改'"
    @click="$emit('reset')"
  >
    <span>{{ title }}</span>
    <el-icon><RefreshLeft /></el-icon>
  </button>
</template>
<style scoped>
.change-indicator {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 4px 8px;
  border: 1px solid var(--color-line);
  background: var(--color-surface);
  font-size: 12px;
  color: var(--ink-700);
  border-radius: 6px;
}
.change-indicator:hover:enabled {
  color: var(--accent-readable);
  border-color: currentColor;
}
.change-indicator:disabled {
  opacity: 0.55;
}
</style>
