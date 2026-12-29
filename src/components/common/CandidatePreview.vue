<script setup lang="ts">
import { computed, onDeactivated, ref } from "vue";
import { ArrowLeft, ArrowRight, EditPen, FullScreen } from "@element-plus/icons-vue";
import type { AppearanceConfig } from "../../types";
import { useCandidatePages } from "../../composables/useCandidatePages";
import CandidateWindow from "./CandidateWindow.vue";
import MistLandscape from "./MistLandscape.vue";

const props = withDefaults(
  defineProps<{
    appearance: Partial<AppearanceConfig>;
    emoji?: boolean;
    comments?: boolean;
    backdrop?: "mist" | "light" | "dark";
  }>(),
  { backdrop: "mist" },
);
const sample = ref("");
const enlarged = ref(false);
const scale = ref(1);
const code = computed(() => sample.value.trim() || "zhong");
const { candidates, page, pageCount, turn } = useCandidatePages(
  () => code.value,
  () => props.appearance.page_size,
  () => props.emoji,
);
onDeactivated(() => {
  sample.value = "";
  enlarged.value = false;
});
</script>

<template>
  <div class="sample-preview">
    <div class="sample-stage" :class="backdrop">
      <MistLandscape v-if="backdrop === 'mist'" />
      <CandidateWindow
        fit
        :appearance="appearance"
        :preedit="code"
        :candidates="candidates"
        :comments="comments"
        @scale="scale = $event"
      />
    </div>
    <el-dialog
      v-model="enlarged"
      title="候选窗预览 · 原始大小"
      width="min(86vw, 1200px)"
      top="7vh"
      append-to-body
      destroy-on-close
    >
      <div class="sample-stage full-size" :class="backdrop">
        <MistLandscape v-if="backdrop === 'mist'" />
        <CandidateWindow
          :appearance="appearance"
          :preedit="code"
          :candidates="candidates"
          :comments="comments"
        />
      </div>
    </el-dialog>
    <div class="sample-tools">
      <el-input
        v-model="sample"
        :prefix-icon="EditPen"
        maxlength="48"
        placeholder="输入拼音试试"
        clearable
        spellcheck="false"
        autocomplete="off"
        aria-label="输入拼音预览候选词"
      />
      <button
        v-for="word in ['zhong', 'nihao', 'women']"
        :key="word"
        type="button"
        class="example"
        :aria-pressed="code === word"
        :title="'使用示例 ' + word"
        @click="sample = word"
      >
        {{ word }}
      </button>
      <div class="sample-pages" role="group" aria-label="示例翻页">
        <button type="button" aria-label="上一页候选词" :disabled="!page" @click="turn(-1)">
          <el-icon><ArrowLeft /></el-icon>
        </button>
        <span aria-live="polite">{{ page + 1 }} / {{ pageCount }}</span>
        <button
          type="button"
          aria-label="下一页候选词"
          :disabled="page + 1 >= pageCount"
          @click="turn(1)"
        >
          <el-icon><ArrowRight /></el-icon>
        </button>
      </div>
      <button
        type="button"
        class="enlarge"
        aria-label="按原始大小查看候选窗"
        title="按原始大小查看"
        @click="enlarged = true"
      >
        <span v-if="scale < 0.995">{{ Math.round(scale * 100) }}%</span>
        <el-icon><FullScreen /></el-icon>
      </button>
    </div>
  </div>
</template>

<style scoped>
.sample-preview {
  min-width: 0;
  display: flex;
  flex-direction: column;
  container-type: inline-size;
}
.sample-stage {
  position: relative;
  flex: 1;
  min-height: var(--preview-height, 170px);
  isolation: isolate;
}
.sample-stage.light,
.sample-stage.dark {
  background:
    radial-gradient(circle, var(--guide) 1px, transparent 1.1px) center / 16px 16px,
    var(--paper);
}
.light {
  --paper: #f1f5fa;
  --guide: #dce3ec;
  --composition-ink: #263a50;
}
.dark {
  --paper: #162135;
  --guide: #2c3a51;
  --composition-ink: #f1f5fa;
}
.ime-viewport {
  position: absolute;
  inset: 0;
}
.full-size {
  height: 66vh;
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.sample-tools,
.sample-pages,
.sample-tools button {
  display: flex;
  align-items: center;
}
.sample-tools {
  padding: 11px 16px;
  gap: 5px;
}
.sample-tools .el-input {
  flex: 1;
  min-width: 0;
  margin-right: 5px;
  --el-input-height: 30px;
}
.sample-tools button {
  justify-content: center;
  background: transparent;
  border: 1px solid transparent;
  border-radius: var(--radius-xs);
  color: var(--ink-600);
  height: 27px;
  padding: 0 6px;
  font: 12px var(--font-mono);
}
.sample-tools button:hover:enabled {
  color: var(--ink-900);
  background: var(--color-surface-hover);
}
.example[aria-pressed="true"] {
  background: var(--color-accent-soft);
  color: var(--accent-readable);
}
.sample-pages {
  gap: 2px;
  padding-left: 9px;
  margin-left: 5px;
  border-left: 1px solid var(--color-line);
  font-size: 12px;
  color: var(--ink-600);
  white-space: nowrap;
}
.sample-pages button {
  font-size: 13px;
  width: 26px;
}
.sample-tools button:disabled {
  color: var(--ink-300);
}
.sample-tools .enlarge {
  color: var(--ink-700);
  gap: 4px;
  border: 1px solid var(--color-line);
  font: 11px var(--font-mono);
  min-width: 28px;
}
.enlarge .el-icon {
  font-size: 14px;
}
@container (max-width: 540px) {
  .example:nth-of-type(3) {
    display: none;
  }
  .sample-tools {
    padding-inline: 12px;
  }
}
@container (max-width: 460px) {
  .sample-tools .example {
    display: none;
  }
  .sample-pages {
    border-left: 0;
    margin-left: 0;
    padding-left: 0;
  }
}
@container (max-width: 335px) {
  .sample-tools {
    flex-wrap: wrap;
    justify-content: space-between;
    padding: 9px;
    gap: 6px 2px;
  }
  .sample-tools .el-input {
    flex-basis: 100%;
    margin-right: 0;
  }
  .sample-pages {
    gap: 0;
    font-size: 11px;
  }
  .sample-pages button {
    width: 20px;
  }
  .sample-tools .enlarge {
    padding-inline: 4px;
  }
}
</style>
