<script setup lang="ts">
import { computed, ref, useTemplateRef, watchPostEffect } from "vue";
import type { AppearanceConfig } from "../../types";
import { cssFontFamily, rimeToCssColor } from "../../utils/rimeColor";
import { compactLayout, previewLayout } from "../../appearance/candidateLayout";
import CandidateText from "./CandidateText.vue";

const props = withDefaults(
  defineProps<{
    appearance?: Partial<AppearanceConfig>;
    preedit: string;
    candidates: readonly string[];
    selected?: number;
    interactive?: boolean;
    fit?: boolean;
    comments?: boolean;
  }>(),
  { selected: 0, appearance: () => ({}) },
);
const emit = defineEmits<{ commit: [word: string]; scale: [ratio: number] }>();
const viewport = useTemplateRef("viewport");
const composition = useTemplateRef("composition");
const scale = ref(1);
const cfg = computed(() => props.appearance);
const labelFont = computed(() => cssFontFamily(cfg.value.label_font_face || cfg.value.font_face));
const vertical = computed(() => cfg.value.horizontal === false);
const inline = computed(() => cfg.value.inline_preedit !== false);
const sampleReadings = new Map([
  ["中", "zhōng"],
  ["种", "zhǒng"],
  ["重", "zhòng"],
  ["仲", "zhòng"],
  ["衷", "zhōng"],
  ["肿", "zhǒng"],
  ["你好", "nǐ hǎo"],
  ["拟好", "nǐ hǎo"],
  ["我们", "wǒ men"],
]);

// Keep Weasel colors scoped to the popup. Inline composition belongs to the host surface.
const popup = computed(() => {
  const c = { ...compactLayout, ...cfg.value };
  const layout = previewLayout(c);
  return {
    fontFamily: cssFontFamily(c.font_face),
    fontSize: c.font_point + "pt",
    borderRadius: c.corner_radius + "px",
    borderWidth: c.border_width + "px",
    borderColor: rimeToCssColor(c.border_color, "#e2e8f0"),
    padding: layout.marginY + "px " + layout.marginX + "px",
    backgroundColor: rimeToCssColor(c.back_color, "#ffffff"),
    color: rimeToCssColor(c.candidate_text_color, "#334155"),
    "--ime-line": layout.codeGap + "px",
    "--ime-gap": layout.candidateGap + "px",
    "--ime-label-gap": layout.labelGap + "px",
    "--ime-curve": c.round_corner + "px",
    "--ime-pad-x": c.hilite_padding_x + "px",
    "--ime-pad-y": c.hilite_padding_y + "px",
    "--ime-comment": rimeToCssColor(c.comment_text_color, "currentColor"),
    "--ime-comment-size": c.comment_font_point + "pt",
    "--ime-code": rimeToCssColor(c.text_color, "#1e293b"),
    "--ime-mark": rimeToCssColor(c.hilited_text_color, "#ffffff"),
    "--ime-mark-bg": rimeToCssColor(c.hilited_back_color, "#2563eb"),
    "--ime-active": rimeToCssColor(c.hilited_candidate_text_color, "#ffffff"),
    "--ime-active-bg": rimeToCssColor(c.hilited_candidate_back_color, "#2563eb"),
    "--ime-label": rimeToCssColor(c.label_color, "currentColor"),
    "--ime-selected-label": rimeToCssColor(c.hilited_label_color, "currentColor"),
  };
});

// Measure the unscaled box, including actual font metrics. Transforms do not
// invalidate the measurements when the panel resizes or a font finishes loading.
watchPostEffect((onCleanup) => {
  const root = viewport.value;
  const box = composition.value;
  if (!props.fit || !root || !box) return;
  const observer = new window.ResizeObserver(() => {
    if (!box.offsetWidth || !box.offsetHeight) return;
    const width = root.clientWidth - 28;
    const height = root.clientHeight - 24;
    if (width <= 0 || height <= 0) return;
    const ratio = Math.min(1, width / box.offsetWidth, height / box.offsetHeight);
    scale.value = ratio;
    emit("scale", ratio);
  });
  observer.observe(root);
  observer.observe(box);
  onCleanup(() => observer.disconnect());
});

// Only move the local viewport. scrollIntoView would also shift the editor or dialog.
watchPostEffect(() => {
  const root = viewport.value;
  const index = props.selected;
  const word = props.candidates[index];
  if (props.fit || !root || !word) return;
  const item = root.querySelectorAll<HTMLElement>(".ime-item")[index];
  if (!item) return;
  if (index === 0) {
    root.scrollTo(0, 0);
    return;
  }
  const bounds = root.getBoundingClientRect();
  const box = item.getBoundingClientRect();
  function delta(start: number, size: number, available: number) {
    if (start < 0 || size >= available) return start;
    return Math.max(0, start + size - available);
  }
  root.scrollBy(
    delta(box.left - bounds.left, box.width, root.clientWidth),
    delta(box.top - bounds.top, box.height, root.clientHeight),
  );
});
</script>

<template>
  <div
    ref="viewport"
    class="ime-viewport"
    :class="{ fit }"
    :tabindex="fit ? undefined : 0"
    role="group"
    aria-label="示例候选词"
  >
    <div
      ref="composition"
      class="ime-composition"
      :style="fit ? { scale: String(scale) } : undefined"
    >
      <div v-if="inline && !interactive" class="ime-inline">{{ preedit }}</div>
      <div class="ime-window" :style="popup">
        <div v-if="!inline" class="ime-header">
          <span>{{ preedit }}</span><span class="ime-mark">{{ candidates[selected] }}</span>
        </div>
        <div class="ime-list" :class="{ vertical }">
          <component
            :is="interactive ? 'button' : 'span'"
            v-for="(word, i) in candidates"
            :key="i"
            :type="interactive ? 'button' : undefined"
            class="ime-item"
            :class="{ selected: i === selected }"
            :aria-current="i === selected ? 'true' : undefined"
            @click="interactive && emit('commit', word)"
          >
            <CandidateText
              :format="cfg.label_font_point === 0 ? '%@' : cfg.candidate_format || '%c.%@'"
              :index="i"
              :word="word"
              :label-font="labelFont"
              :label-size="(cfg.label_font_point ?? compactLayout.label_font_point) + 'pt'"
              :label-color="i === selected ? 'var(--ime-selected-label)' : 'var(--ime-label)'"
            />
            <span v-if="comments && i < 2 && cfg.comment_font_point !== 0" class="ime-comment">{{
              sampleReadings.get(word) || preedit
            }}</span>
          </component>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ime-viewport {
  display: flex;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 16px;
  scrollbar-width: thin;
  overscroll-behavior: contain;
}
.ime-viewport:focus-visible {
  outline-offset: -3px;
}
.ime-viewport.fit {
  overflow: clip;
  align-items: center;
  justify-content: center;
  padding: 0;
}
.fit .ime-composition {
  margin: 0;
}
.ime-composition {
  flex: none;
  margin: auto;
  white-space: nowrap;
  line-height: 1.45;
  text-align: left;
}
.ime-inline {
  display: flex;
  align-items: center;
  width: fit-content;
  padding: 0 3px;
  margin-bottom: 6px;
  color: var(--composition-ink, var(--ink-900));
  font: 15px/1.5 var(--font-mono);
  text-decoration: underline;
  text-underline-offset: 4px;
}
.ime-inline::after {
  content: "";
  width: 1.5px;
  height: 1.1em;
  background: currentColor;
  margin-left: 2px;
}
.ime-window {
  border-style: solid;
  box-shadow:
    0 9px 20px -7px rgb(12 33 58 / 25%),
    0 2px 5px rgb(12 33 58 / 8%);
  user-select: none;
}
.ime-header {
  display: flex;
  align-items: baseline;
  gap: 6px;
  color: var(--ime-code);
  margin-bottom: var(--ime-line);
}
.ime-mark {
  color: var(--ime-mark);
  position: relative;
  isolation: isolate;
  margin-left: var(--ime-pad-x);
}
.ime-list {
  display: flex;
  align-items: baseline;
  gap: var(--ime-gap);
}
.ime-list.vertical {
  flex-direction: column;
  align-items: stretch;
}
.ime-item {
  position: relative;
  isolation: isolate;
  border: 0;
  border-radius: var(--ime-curve);
  padding: 0;
  font: inherit;
  background: transparent;
  text-align: left;
  color: inherit;
}
.ime-comment {
  font-size: var(--ime-comment-size);
  margin-inline-start: var(--ime-label-gap);
  color: var(--ime-comment);
}
.selected .ime-comment {
  color: var(--ime-selected-label);
}
.ime-item.selected {
  color: var(--ime-active);
}
.ime-item.selected::before,
.ime-mark::before {
  position: absolute;
  content: "";
  z-index: -1;
  inset: calc(-1 * var(--ime-pad-y)) calc(-1 * var(--ime-pad-x));
  background: var(--ime-active-bg);
  border-radius: var(--ime-curve);
}
.ime-mark::before {
  background: var(--ime-mark-bg);
}
button.ime-item:hover,
button.ime-item:focus-visible {
  outline: 1px solid currentColor;
  outline-offset: -1px;
}
</style>
