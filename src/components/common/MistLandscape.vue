<script setup lang="ts">
import { useId } from "vue";

// Keep fragment references local when two preview panels are mounted.
const tree = useId() + "-pine";
const groves = [
  [2, 184, 1.12],
  [15, 180, 0.66],
  [22, 190, 0.94],
  [33, 187, 0.58],
  [43, 190, 0.76],
  [51, 191, 0.45],
  [60, 198, 0.68],
  [70, 201, 0.5],
  [83, 201, 0.68],
  [95, 204, 0.32],
  [102, 201, 0.41],
  [113, 205, 0.28],
  [473, 206, 0.36],
  [483, 203, 0.47],
  [490, 204, 0.28],
  [500, 202, 0.52],
  [509, 197, 0.32],
  [518, 198, 0.62],
  [526, 196, 0.42],
  [540, 193, 0.74],
  [551, 195, 0.48],
  [560, 194, 0.95],
  [571, 194, 0.65],
  [582, 187, 1.17],
  [597, 188, 0.85],
];
</script>

<template>
  <div class="mist" aria-hidden="true">
    <svg viewBox="0 0 600 212" preserveAspectRatio="none">
      <defs>
        <path
          :id="tree"
          d="M0 -50 -3 -39 -1 -40 -6 -32 -3 -33 -8 -25 -4 -27 -11 -17 -5 -19 -13 -9 -6 -11 -15 -4 -1 -7 -1 1 1 1 1 -7 15 -4 7 -11 12 -10 5 -19 10 -17 4 -27 8 -25 3 -33 6 -32 1 -40 3 -39 Z"
        />
      </defs>
      <g fill="currentColor">
        <path
          opacity=".09"
          d="M0 84 25 99 54 107 71 102 112 127 141 119 177 132 197 128 216 141 278 155 339 140 375 146 418 122 442 128 471 112 486 112 539 77 549 80 582 56 600 61V212H0Z"
        />
        <path
          opacity=".13"
          d="M0 109 25 120 43 118 92 144 127 137 156 147 184 144 232 155 274 163 331 166 400 142 422 147 461 137 494 133 538 105 561 111 600 89V212H0Z"
        />
        <path
          opacity=".16"
          d="M0 124 41 147 72 149 103 163 156 169 212 181 339 189 403 161 458 159 498 140 518 145 569 123 600 121V212H0Z"
        />
      </g>
      <path fill="var(--mist-sky)" opacity=".77" d="M0 153Q99 150 190 162T410 165T600 138V212H0Z" />
      <path
        fill="currentColor"
        opacity=".12"
        d="M0 148Q62 149 128 180L202 196 376 205 466 183 500 169 518 170Q570 143 600 148V212H0Z"
      />
      <g fill="currentColor" opacity=".39">
        <path d="M0 168Q80 196 150 206L212 212H0ZM600 174Q514 203 448 208L400 212H600Z" />
        <use
          v-for="([x, y, scale], i) in groves"
          :key="i"
          :href="'#' + tree"
          :transform="'translate(' + x + ' ' + y + ') scale(' + scale + ')'"
        />
      </g>
      <path
        fill="currentColor"
        opacity=".29"
        d="M0 181Q38 178 104 202L142 212H0ZM600 180Q576 176 525 199L494 212H600Z"
      />
    </svg>
    <svg
      class="flight"
      viewBox="0 0 86 42"
      fill="none"
      stroke="currentColor"
      stroke-linecap="round"
    >
      <path d="M15 24q5 -1 8 3q1 -4 7 -5 M41 14q6 0 10 4q2 -5 9 -7 M65 26q4 -1 6 2q2 -3 5 -3" />
    </svg>
  </div>
</template>

<style scoped>
.mist,
.mist svg:first-child {
  position: absolute;
  inset: 0;
  height: 100%;
  width: 100%;
  pointer-events: none;
}
.mist {
  --mist-sky: color-mix(in srgb, var(--color-accent) 11%, var(--color-surface));
  background: linear-gradient(174deg, var(--mist-sky), var(--color-surface) 84%);
  color: color-mix(in srgb, var(--color-accent) 43%, var(--ink-900));
  overflow: hidden;
}
.mist::before {
  content: "";
  position: absolute;
  width: 36px;
  aspect-ratio: 1;
  top: 16%;
  left: 12%;
  border-radius: 50%;
  background: #fffefa;
  box-shadow: 0 0 24px 7px rgb(255 255 255 / 44%);
}
html[data-theme="dark"] .mist::before {
  opacity: 0.7;
}
.flight {
  position: absolute;
  width: 13%;
  top: 9%;
  right: 10%;
  opacity: 0.69;
}
</style>
