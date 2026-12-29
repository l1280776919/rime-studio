<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { storeToRefs } from "pinia";
import { useRoute, useRouter } from "vue-router";
import zhCn from "element-plus/es/locale/lang/zh-cn";
import { ElMessage, ElMessageBox } from "element-plus";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import AppSidebar from "./components/layout/AppSidebar.vue";
import AppTopbar from "./components/layout/AppTopbar.vue";
import AppStatusbar from "./components/layout/AppStatusbar.vue";
import DeploymentResultBanner from "./components/layout/DeploymentResultBanner.vue";
import { guardUnsavedNavigation } from "./composables/guardUnsavedNavigation";
import { useDraftStore, usePageDraft } from "./composables/usePageDraft";
import { useTrayActions } from "./composables/useTrayActions";
import { useStudioStore } from "./stores/studio";
import { isPageKey, pages, type PageKey } from "./navigation";

// ── Lazy page components ──────────────────────────
const AboutPage = defineAsyncComponent(() => import("./pages/AboutPage.vue"));
const AiAssistantPage = defineAsyncComponent(() => import("./pages/AiAssistantPage.vue"));
const AppearancePage = defineAsyncComponent(() => import("./pages/AppearancePage.vue"));
const BackupsPage = defineAsyncComponent(() => import("./pages/BackupsPage.vue"));
const ConfigEditorPage = defineAsyncComponent(() => import("./pages/ConfigEditorPage.vue"));
const DictionariesPage = defineAsyncComponent(() => import("./pages/DictionariesPage.vue"));
const OverviewPage = defineAsyncComponent(() => import("./pages/OverviewPage.vue"));
const PhrasesPage = defineAsyncComponent(() => import("./pages/PhrasesPage.vue"));
const QuickSettingsPage = defineAsyncComponent(() => import("./pages/QuickSettingsPage.vue"));
const SchemasPage = defineAsyncComponent(() => import("./pages/SchemasPage.vue"));

const studio = useStudioStore();
const {
  env,
  scanning,
  status,
  deploying,
  installingRecipe,
  backups,
  backingUp,
  restoringBackup,
  deletingBackup,
  restartingServer,
  hasDeployer,
  mutationBusy,
} = storeToRefs(studio);

const route = useRoute();
const router = useRouter();
const editorDirty = ref(false);
const drafts = useDraftStore();
usePageDraft("editor", editorDirty);
useTrayActions();

const activePage = computed<PageKey>(() => {
  const name = String(route.name ?? "overview");
  return isPageKey(name) ? name : "overview";
});

const removeNavigationGuard = guardUnsavedNavigation(
  router,
  () => editorDirty.value,
  async () => {
    await ElMessageBox.confirm("配置编辑器中有未保存的修改，确定要离开吗？", "未保存的修改", {
      confirmButtonText: "放弃修改并离开",
      cancelButtonText: "继续编辑",
      closeOnHashChange: false,
      type: "warning",
    });
    editorDirty.value = false;
    return true;
  },
);

async function navigateTo(key: string) {
  if (key === "configs") key = "editor";
  if (!isPageKey(key) || key === activePage.value) return;
  await router.push({ name: key });
}
async function previewTheme(name: string) {
  await router.push({ name: "appearance", query: { previewTheme: name } });
}
async function navigateSetting(id: string) {
  await router.push({ name: "quick", query: { setting: id } });
}
const elapsedSeconds = ref(0);
let elapsedTimer: ReturnType<typeof setInterval> | undefined;

const contentRoot = ref<HTMLElement>();
// 切换功能时回到页首；同一页面的定位参数仍由页面自行处理。
function resetScroll() {
  contentRoot.value?.scrollTo({ top: 0, behavior: "instant" });
}

let envRefreshTimer: ReturnType<typeof setTimeout> | undefined;
let unlistenCloseRequested: UnlistenFn | undefined;

function afterSave() {
  studio.markSaved();
  clearTimeout(envRefreshTimer);
  if (deploying.value) return;
  envRefreshTimer = setTimeout(() => {
    void studio.loadEnvironment();
  }, 300);
}

watch(
  deploying,
  (active) => {
    // 保存并部署只在部署结束后刷新一次。
    if (active) clearTimeout(envRefreshTimer);
  },
  { flush: "sync" },
);

// ── Busy / Elapsed timer ──────────────────────────
const isBusy = computed(() => scanning.value || mutationBusy.value);

function startElapsedTimer() {
  stopElapsedTimer();
  elapsedSeconds.value = 0;
  elapsedTimer = setInterval(() => {
    elapsedSeconds.value++;
  }, 1000);
}

function stopElapsedTimer() {
  if (elapsedTimer !== undefined) {
    clearInterval(elapsedTimer);
    elapsedTimer = undefined;
  }
}

watch(isBusy, (busy) => {
  if (busy) {
    startElapsedTimer();
  } else {
    stopElapsedTimer();
    elapsedSeconds.value = 0;
  }
});

let hideNotified = false;
let disposed = false;

// ── Lifecycle ──────────────────────────────────────
onMounted(async () => {
  void studio.loadEnvironment();

  try {
    const unlisten = await getCurrentWindow().onCloseRequested(async (event) => {
      event.preventDefault();
      await getCurrentWindow().hide();
      if (!hideNotified) {
        hideNotified = true;
        ElMessage.info({
          message: "应用已最小化到系统托盘，可在右下角托盘图标唤起或退出",
          duration: 3500,
        });
      }
    });
    if (disposed) unlisten();
    else unlistenCloseRequested = unlisten;
  } catch (err) {
    console.error("Failed to register close requested listener:", err);
  }
});

onBeforeUnmount(() => {
  disposed = true;
  removeNavigationGuard();
  stopElapsedTimer();
  if (envRefreshTimer) clearTimeout(envRefreshTimer);
  unlistenCloseRequested?.();
});
</script>

<template>
  <el-config-provider :locale="zhCn">
    <main class="studio-shell">
      <button type="button" class="skip-to-content" @click="contentRoot?.focus()">
        跳到主要内容
      </button>
      <AppSidebar
        :env="env"
        :active-page="activePage"
        :dirty-pages="drafts.dirtyPages"
        @navigate="navigateTo"
        @open-folder="studio.openKnownPath('open_rime_user_dir')"
      />

      <section class="workspace surface">
        <AppTopbar
          :page-title="pages[activePage].label"
          :pending-deploy="studio.pendingDeploy"
          :scanning="scanning"
          :has-deployer="hasDeployer"
          :deploying="deploying"
          :restarting-server="restartingServer"
          :busy="mutationBusy"
          @refresh="studio.loadEnvironment"
          @deploy="studio.deploy"
          @restart-server="studio.restartWeaselServer"
          @navigate="navigateTo"
          @preview-theme="previewTheme"
          @navigate-setting="navigateSetting"
          @create-backup="studio.createManualBackup"
        />

        <DeploymentResultBanner
          :result="studio.lastDeploy"
          :busy="mutationBusy"
          :has-deployer="hasDeployer"
          @retry="studio.deploy"
          @navigate="navigateTo"
        />
        <div
          id="page-content"
          ref="contentRoot"
          class="page-container"
          tabindex="-1"
          :aria-label="pages[activePage].label"
        >
          <Transition name="page" mode="out-in" @before-enter="resetScroll">
            <KeepAlive exclude="ConfigEditorPage">
              <OverviewPage
                v-if="activePage === 'overview'"
                key="overview"
                @deploy="studio.deploy"
                @saved="afterSave"
                @navigate="navigateTo"
                @navigate-setting="navigateSetting"
              />

              <QuickSettingsPage
                v-else-if="activePage === 'quick'"
                key="quick"
                :env="env"
                :installing-recipe="installingRecipe"
                @saved="afterSave"
                @deploy="studio.deploy"
                @install="studio.installRimeIce"
              />

              <SchemasPage
                v-else-if="activePage === 'schemas'"
                key="schemas"
                :env="env"
                @saved="afterSave"
                @deploy="studio.deploy"
                @install="studio.installRimeIce"
              />

              <AppearancePage
                v-else-if="activePage === 'appearance'"
                key="appearance"
                :env="env"
                @saved="afterSave"
                @deploy="studio.deploy"
              />

              <PhrasesPage
                v-else-if="activePage === 'phrases'"
                key="phrases"
                :env="env"
                @saved="afterSave"
                @deploy="studio.deploy"
              />

              <DictionariesPage
                v-else-if="activePage === 'dictionaries'"
                key="dictionaries"
                :env="env"
                @open-path="studio.openKnownPath"
                @deploy="studio.deploy"
              />

              <AiAssistantPage
                v-else-if="activePage === 'ai'"
                key="ai"
                @saved="afterSave"
                @deploy="studio.deploy"
              />

              <BackupsPage
                v-else-if="activePage === 'backups'"
                key="backups"
                :backups="backups"
                :backing-up="backingUp"
                :restoring-backup="restoringBackup"
                :deleting-backup="deletingBackup"
                @create-backup="studio.createManualBackup"
                @open-backup="studio.openBackupDir"
                @restore-backup="studio.restoreBackup"
                @delete-backup="studio.deleteBackupEntry"
              />

              <ConfigEditorPage
                v-else-if="activePage === 'editor'"
                key="editor"
                :env="env"
                @saved="afterSave"
                @deploy="studio.deploy"
                @dirty-change="editorDirty = $event"
              />

              <AboutPage v-else-if="activePage === 'about'" key="about" />
            </KeepAlive>
          </Transition>
        </div>

        <AppStatusbar
          :status="status"
          :drafts="drafts.dirtyPages"
          :scan-error="studio.scanError"
          :pending-deploy="studio.pendingDeploy"
          :has-deployer="hasDeployer"
          :scanned="Boolean(env)"
          :is-busy="isBusy"
          :elapsed-seconds="elapsedSeconds"
          :deploying="deploying"
          @refresh="studio.loadEnvironment"
          @navigate="navigateTo"
          @cancel-deploy="studio.cancelDeploy"
        />
      </section>
    </main>
  </el-config-provider>
</template>
