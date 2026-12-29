<script setup lang="ts">
import { computed } from "vue";
import { formatCandidateLabel } from "../../utils/rimeColor";

const props = defineProps<{
  format: string;
  index: number;
  word: string;
  labelFont: string;
  labelSize: string;
  labelColor?: string;
}>();

const parts = computed(() => formatCandidateLabel(props.format, props.index, props.word).parts);
const labelStyle = computed(() => ({
  fontSize: props.labelSize,
  fontFamily: props.labelFont,
  color: props.labelColor,
}));
</script>

<template>
  <span class="candidate-text">
    <span
      v-for="(part, i) in parts"
      :key="i"
      :class="{ word: !part.label }"
      :style="part.label ? labelStyle : undefined"
      >{{ part.text }}</span
    >
  </span>
</template>

<style scoped>
.candidate-text {
  white-space: pre;
}
.candidate-text > span + .word {
  margin-inline-start: var(--ime-label-gap, 0);
}
</style>
