<script setup lang="ts">
import { FolderOpened, Moon, Sunny } from "@element-plus/icons-vue";
import { navigationGroups, pages, type PageKey } from "../../navigation";
import type { RimeEnvironment } from "../../types";
import { useTheme } from "../../composables/useTheme";
import appLogo from "../../assets/logo.png";
import WorkbenchThemePicker from "../common/WorkbenchThemePicker.vue";

defineProps<{ env?: RimeEnvironment; activePage: PageKey; dirtyPages: PageKey[] }>();
defineEmits<{ navigate: [key: PageKey]; openFolder: [] }>();
const { isDark, toggleTheme } = useTheme();
</script>

<template>
  <aside class="sidebar">
    <div class="brand" data-tauri-drag-region>
      <img :src="appLogo" alt="" class="brand-mark" draggable="false" data-tauri-drag-region />
      <span class="brand-title" data-tauri-drag-region>Rime Studio</span>
      <button
        type="button"
        class="theme-btn"
        :title="isDark ? '切换至浅色模式' : '切换至深色模式'"
        :aria-label="isDark ? '切换至浅色模式' : '切换至深色模式'"
        @click="toggleTheme"
      >
        <el-icon :size="17"><Sunny v-if="isDark" /><Moon v-else /></el-icon>
      </button>
    </div>

    <nav class="nav-container custom-scrollbar" aria-label="工作台导航">
      <div v-for="group in navigationGroups" :key="group.label" class="nav-group">
        <span class="nav-group-title">{{ group.label }}</span>
        <button
          v-for="key in group.keys"
          :key="key"
          type="button"
          class="nav-pill"
          :aria-current="activePage === key ? 'page' : undefined"
          :title="pages[key].label + (dirtyPages.includes(key) ? ' · 有未保存修改' : '')"
          :aria-description="dirtyPages.includes(key) ? '有未保存修改' : undefined"
          :aria-label="pages[key].label"
          @click="$emit('navigate', key)"
        >
          <el-icon class="nav-icon"><component :is="pages[key].icon" /></el-icon>
          <span class="nav-label">{{ pages[key].label }}</span>
          <span v-if="dirtyPages.includes(key)" class="draft-dot" aria-hidden="true" />
        </button>
      </div>
    </nav>

    <div class="sidebar-footer">
      <WorkbenchThemePicker />
      <button
        type="button"
        class="directory"
        :disabled="!env?.user_dir"
        :title="env?.user_dir ? '打开 ' + env.user_dir : '等待扫描 Rime 目录'"
        aria-label="打开 Rime 配置目录"
        @click="$emit('openFolder')"
      >
        <el-icon :size="17"><FolderOpened /></el-icon>
        <span class="directory-text">
          <strong>配置目录</strong>
          <span>{{ env?.user_dir || "等待扫描" }}</span>
        </span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  padding: 0 12px 10px;
  background: var(--color-sidebar-bg);
  border-right: 1px solid var(--color-line-soft);
  user-select: none;
}
.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 60px;
  padding: 0 5px;
}
.brand-mark {
  width: 31px;
  height: 31px;
  border-radius: 9px;
  box-shadow: var(--shadow-sm);
}
.brand-title {
  white-space: nowrap;
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.025em;
  color: var(--ink-900);
}
.theme-btn,
.nav-pill,
.directory {
  display: flex;
  align-items: center;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--ink-700);
}
.theme-btn {
  justify-content: center;
  width: 30px;
  height: 30px;
  margin-left: auto;
}
.theme-btn:hover,
.nav-pill:hover,
.directory:enabled:hover {
  color: var(--ink-900);
  background: var(--color-surface-hover);
}
.nav-container {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 6px 2px;
}
.nav-group {
  display: grid;
  gap: 3px;
}
.nav-group + .nav-group {
  margin-top: clamp(14px, 2.4vh, 26px);
}
.nav-group-title {
  font-size: 11px;
  letter-spacing: 0.06em;
  font-weight: 600;
  color: var(--ink-500);
  padding: 0 11px 4px;
}
.nav-pill {
  position: relative;
  gap: 12px;
  padding: 0 12px;
  height: 38px;
  border-radius: 8px;
  font-size: 14px;
  font-weight: 500;
}
.draft-dot {
  margin-left: auto;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--amber-500);
}
@media (max-width: 1040px) {
  .draft-dot {
    position: absolute;
    top: 5px;
    right: 5px;
  }
}
.nav-icon {
  font-size: 17px;
  color: var(--ink-500);
}
.nav-pill[aria-current] {
  color: var(--accent-readable);
  background: color-mix(in srgb, var(--color-accent) 13%, var(--color-surface));
  font-weight: 650;
}
.nav-pill[aria-current]::before {
  content: "";
  position: absolute;
  left: 0;
  width: 3px;
  height: 17px;
  border-radius: 3px;
  background: var(--action-bg);
}
.nav-pill[aria-current] .nav-icon {
  color: var(--accent-readable);
}
.sidebar-footer {
  border-top: 1px solid var(--color-line-soft);
  padding-top: 12px;
  display: grid;
  gap: 6px;
}
.directory {
  width: 100%;
  padding: 6px 9px;
  gap: 9px;
  min-width: 0;
  text-align: left;
}
.directory-text {
  display: grid;
  min-width: 0;
}
.directory-text strong {
  font-weight: 550;
  font-size: 12px;
}
.directory-text > span {
  font: 11px/1.5 var(--font-mono);
  color: var(--ink-500);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.nav-pill:focus-visible {
  outline-offset: -2px;
}
@media (max-height: 725px) {
  .brand {
    min-height: 52px;
  }
  .nav-container {
    padding-block: 2px;
  }
  .nav-group {
    gap: 2px;
  }
  .nav-group + .nav-group {
    margin-top: 9px;
  }
  .nav-pill {
    height: 33px;
  }
  .sidebar-footer {
    padding-top: 7px;
  }
}
@media (max-width: 1040px) {
  .sidebar {
    padding-inline: 9px;
  }
  .brand {
    flex-direction: column;
    padding: 14px 0 8px;
    gap: 8px;
  }
  .theme-btn {
    margin: 0;
  }
  .brand-title,
  .nav-group-title,
  .nav-label,
  .directory-text {
    display: none;
  }
  .nav-group + .nav-group {
    border-top: 1px solid var(--color-line);
    margin-top: 9px;
    padding-top: 9px;
  }
  .nav-pill,
  .directory {
    padding-inline: 0;
    justify-content: center;
  }
  .nav-icon {
    font-size: 19px;
  }
}
</style>
