<script setup lang="ts">
import { computed, ref, watch, onDeactivated } from "vue";
import { ArrowLeft, ArrowRight, ChatLineRound, Delete } from "@element-plus/icons-vue";
import type { AppearanceConfig } from "../../types";
import { api } from "../../api";
import { useCandidatePages } from "../../composables/useCandidatePages";
import RealInputTest from "./RealInputTest.vue";
import CandidateWindow from "./CandidateWindow.vue";

const props = defineProps<{
  appearance?: AppearanceConfig;
  compact?: boolean;
}>();

const visible = ref(false);
const inputBuffer = ref("");
const committedText = ref("");
const sandboxInputRef = ref<HTMLInputElement>();
const loadedAppearance = ref<AppearanceConfig>();
const loading = ref(false);
const readError = ref(false);
const samples = ["zhong", "nihao", "shurufa", "ceshi", "date", "=100/4"];
const appearance = computed(() => props.appearance ?? loadedAppearance.value);
const { candidates, selected, page, pageCount, turn, move, reset } = useCandidatePages(
  () => inputBuffer.value,
  () => appearance.value?.page_size,
);

function quickTry(sample: string) {
  inputBuffer.value = sample;
  reset();
  if (visible.value) sandboxInputRef.value?.focus();
}
function commitCandidate(word: string) {
  committedText.value += word;
  quickTry("");
}
function clearAll() {
  committedText.value = "";
  quickTry("");
}
function handleKeyDown(e: KeyboardEvent) {
  if (
    !inputBuffer.value ||
    e.isComposing ||
    e.keyCode === 229 ||
    e.ctrlKey ||
    e.metaKey ||
    e.altKey
  )
    return;
  if (inputBuffer.value.trimStart().startsWith("=") && /^[0-9.+=-]$/.test(e.key)) return;

  if (/^[0-9]$/.test(e.key)) {
    const word = candidates.value[e.key === "0" ? 9 : Number(e.key) - 1];
    if (!word) return;
    commitCandidate(word);
  } else if (e.key === " ") {
    commitCandidate(candidates.value[selected.value] ?? inputBuffer.value);
  } else if (e.key === "Enter") {
    commitCandidate(inputBuffer.value);
  } else if (["PageDown", ".", "="].includes(e.key)) {
    if (!turn(1)) return;
  } else if (["PageUp", ",", "-"].includes(e.key)) {
    if (!turn(-1)) return;
  } else if (e.key === "ArrowDown" || e.key === "ArrowRight") {
    move(1);
  } else if (e.key === "ArrowUp" || e.key === "ArrowLeft") {
    move(-1);
  } else return;
  e.preventDefault();
}

// Each open owns its request. A slow read must not override a newer preview.
watch(visible, async (open, _, onCleanup) => {
  if (!open) {
    clearAll();
    return;
  }
  if (props.appearance) return;
  let current = true;
  onCleanup(() => {
    current = false;
  });
  loadedAppearance.value = undefined;
  loading.value = true;
  readError.value = false;
  try {
    const result = await api.getAppearance();
    if (current) loadedAppearance.value = result;
  } catch {
    if (current) readError.value = true;
  } finally {
    if (current) loading.value = false;
  }
});
onDeactivated(() => {
  visible.value = false;
});

function openSandbox() {
  visible.value = true;
}
defineExpose({ openSandbox });
</script>

<template>
  <div class="typing-sandbox-wrapper" :class="{ compact }">
    <el-button
      :text="compact"
      :icon="ChatLineRound"
      title="使用内置示例词条模拟输入"
      class="sandbox-trigger-btn"
      @click="openSandbox"
      >{{ compact ? "模拟预览" : "模拟当前外观" }}</el-button
    >
    <RealInputTest v-if="compact" compact />
    <el-dialog
      v-model="visible"
      title="模拟外观预览"
      top="6vh"
      width="660px"
      append-to-body
      class="sandbox-dialog"
      destroy-on-close
      @opened="sandboxInputRef?.focus()"
    >
      <div class="sandbox-container">
        <p class="sandbox-tips">
          使用内置词条模拟{{
            props.appearance ? "当前编辑中的外观" : "已保存的外观"
          }}。验证实际词库和 Lua 请用顶栏的「输入验证」。
        </p>
        <div class="quick-try-row">
          <button
            v-for="sample in samples"
            :key="sample"
            type="button"
            class="clickable-tag"
            :aria-pressed="sample === inputBuffer"
            @click="quickTry(sample)"
          >
            {{ sample }}
          </button>
        </div>
        <input
          ref="sandboxInputRef"
          v-model="inputBuffer"
          type="text"
          aria-label="模拟输入编码"
          autocomplete="off"
          :maxlength="128"
          spellcheck="false"
          class="sandbox-real-input"
          placeholder="输入拼音或点击示例"
          @keydown="handleKeyDown"
        />
        <p v-if="readError" class="read-error" role="alert">未能读取外观配置，暂用默认样式模拟。</p>
        <div v-if="inputBuffer.trim()" class="candidate-stage">
          <span v-if="loading" role="status">正在读取外观…</span>
          <CandidateWindow
            v-else
            :preedit="inputBuffer"
            :appearance="appearance"
            :candidates="candidates"
            :selected="selected"
            interactive
            @commit="commitCandidate"
          />
          <div v-if="pageCount > 1" class="pager">
            <el-button
              text
              :icon="ArrowLeft"
              aria-label="上一页候选词"
              :disabled="page === 0"
              @click="
                turn(-1);
                sandboxInputRef?.focus();
              "
            />
            <span aria-live="polite">{{ page + 1 }} / {{ pageCount }}</span>
            <el-button
              text
              :icon="ArrowRight"
              aria-label="下一页候选词"
              :disabled="page + 1 >= pageCount"
              @click="
                turn(1);
                sandboxInputRef?.focus();
              "
            />
          </div>
        </div>
        <p class="sandbox-keys">
          方向键选词，空格确认，数字键直接选词，逗号和句号翻页，回车提交原文。
        </p>
        <div class="committed-box">
          <div class="box-title">已上屏</div>
          <div class="committed-content" aria-live="polite">
            {{ committedText || "选词后显示在这里" }}
          </div>
        </div>
      </div>
      <template #footer>
        <el-button :icon="Delete" :disabled="!committedText && !inputBuffer" @click="clearAll"
          >清空</el-button
        >
        <el-button type="primary" @click="visible = false">完成</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.typing-sandbox-wrapper,
.quick-try-row,
.pager {
  display: flex;
  align-items: center;
}
.compact :deep(.el-button) {
  color: var(--ink-700);
  height: 32px;
  margin: 0;
  font-size: 13px;
  padding-inline: 9px;
  font-weight: 500;
}
.sandbox-container {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
}
.sandbox-tips,
.sandbox-keys,
.read-error {
  margin: 0;
  color: var(--ink-600);
  line-height: 1.6;
  font-size: 13px;
}
.read-error {
  color: var(--warning-readable);
}
.quick-try-row {
  gap: 8px;
}
.clickable-tag {
  padding: 5px 9px;
  font: 13px var(--font-mono);
  background: var(--color-surface-soft);
  color: var(--ink-700);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-xs);
}
.clickable-tag:hover,
.clickable-tag[aria-pressed="true"] {
  color: var(--accent-readable);
  background: var(--color-accent-soft);
  border-color: var(--brand-300);
}
.sandbox-real-input {
  width: 100%;
  padding: 10px 14px;
  font: 16px/1.55 var(--font-mono);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-sm);
  background: var(--color-surface);
  color: var(--ink-900);
}
.sandbox-real-input:focus {
  outline: none;
  border-color: var(--color-accent);
  box-shadow: var(--shadow-glow);
}
.candidate-stage {
  background: var(--color-surface-soft);
  border-radius: var(--radius-sm);
  min-height: 48px;
}
.ime-viewport {
  max-height: clamp(116px, 27vh, 300px);
}
.pager {
  justify-content: center;
  gap: 6px;
  padding-bottom: 4px;
  font-size: 12px;
}
.committed-box {
  border-top: 1px solid var(--color-line);
  padding: 14px 0 0;
}
.box-title {
  font-size: 12px;
  color: var(--ink-500);
}
.committed-content {
  font-size: 16px;
  line-height: 1.7;
  color: var(--ink-900);
  max-height: 16vh;
  overflow: auto;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
