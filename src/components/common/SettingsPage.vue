<script setup lang="ts">
import { useTemplateRef } from "vue";

defineProps<{
  title: string;
  ready: boolean;
  loading: boolean;
  error?: string | null;
}>();
defineEmits<{ retry: [] }>();
const root = useTemplateRef("root");
defineExpose({ root });
</script>

<template>
  <div ref="root" v-loading="ready && loading" :aria-busy="loading">
    <slot v-if="ready" />
    <el-skeleton v-else-if="loading" animated :rows="7" />
    <el-result
      v-else
      icon="warning"
      :title="'无法读取' + title"
      :sub-title="error || '请检查配置后重试'"
    >
      <template #extra
        ><el-button type="primary" @click="$emit('retry')">重新读取</el-button></template
      >
    </el-result>
  </div>
</template>
