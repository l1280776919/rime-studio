import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api } from "../api";
import { formatInvokeError } from "../utils/error";
import type {
  BackupEntry,
  ConfigPreview,
  DeployProgress,
  DeployResult,
  RimeEnvironment,
} from "../types";

export const useStudioStore = defineStore("studio", () => {
  const env = ref<RimeEnvironment>();
  const scanning = ref(false);
  const scanError = ref("");
  const backupError = ref("");
  const loadingBackups = ref(false);
  const detailsLoading = ref(false);
  const status = ref("启动中...");
  const deploying = ref(false);
  const lastDeploy = ref<DeployResult>();
  const pendingDeploy = ref(false);
  let saveVersion = 0;
  function markSaved() {
    ++saveVersion;
    pendingDeploy.value = true;
    // 之前的成功提示不代表刚刚保存的这批配置已经部署。
    if (lastDeploy.value?.success) lastDeploy.value = undefined;
  }
  const installingRecipe = ref<string>();
  const log = ref("");
  const backups = ref<BackupEntry[]>([]);
  const backingUp = ref(false);
  const restoringBackup = ref<string>();
  const deletingBackup = ref<string>();
  const restartingServer = ref(false);
  const syncing = ref(false);
  const migrationBusy = ref(false);
  const writingSettings = ref(false);

  let scanVersion = 0;
  let healthVersion = 0;
  let backupsVersion = 0;
  const mutationBusy = computed(
    () =>
      deploying.value ||
      !!installingRecipe.value ||
      backingUp.value ||
      !!restoringBackup.value ||
      !!deletingBackup.value ||
      restartingServer.value ||
      syncing.value ||
      writingSettings.value ||
      migrationBusy.value,
  );

  const hasDeployer = computed(() => Boolean(env.value?.deployer_path));

  async function loadBackups() {
    const version = ++backupsVersion;
    loadingBackups.value = true;
    try {
      const result = await api.listBackups();
      if (version === backupsVersion) {
        backups.value = result;
        backupError.value = "";
      }
    } catch (error) {
      if (version === backupsVersion) {
        backupError.value = formatInvokeError(error);
        ElMessage.warning(`刷新备份列表失败：${backupError.value}`);
      }
    } finally {
      if (version === backupsVersion) loadingBackups.value = false;
    }
  }

  async function loadEnvironment() {
    const version = ++scanVersion;
    scanning.value = true;
    scanError.value = "";
    if (!mutationBusy.value) status.value = "正在扫描 Rime 配置...";
    // 文件快照列表无需等待环境探测，两者各自处理过期响应与错误。
    const backupRequest = loadBackups();
    try {
      const result = await api.scanEnvironment();
      if (version !== scanVersion) return;
      env.value = result;
      await backupRequest;
      if (version !== scanVersion) return;
      if (!mutationBusy.value) status.value = "扫描完成";
    } catch (error) {
      if (version === scanVersion) {
        scanError.value = formatInvokeError(error);
        if (!mutationBusy.value) status.value = `扫描失败：${scanError.value}`;
        ElMessage.error(`扫描失败：${scanError.value}`);
      }
    } finally {
      if (version === scanVersion) scanning.value = false;
    }
  }

  async function loadDictionaryHealth() {
    const version = ++healthVersion;
    const environment = env.value;
    detailsLoading.value = true;
    try {
      const health = await api.scanDictionaryHealth();
      if (version === healthVersion && env.value === environment && environment) {
        // 仅更新统计，保留对象引用，避免触发所有文档的配置重读。
        environment.sogou_health = health ?? undefined;
      }
    } catch (error) {
      if (version === healthVersion && env.value === environment) log.value = String(error);
    } finally {
      if (version === healthVersion) detailsLoading.value = false;
    }
  }

  async function deploy() {
    if (mutationBusy.value) return;
    const submitted = saveVersion;
    deploying.value = true;
    lastDeploy.value = undefined;
    status.value = "正在重新部署小狼毫...";
    let unlisten: UnlistenFn | undefined;
    try {
      try {
        unlisten = await listen<DeployProgress>("deploy-progress", (event) => {
          status.value = event.payload.stage;
          if (event.payload.log) log.value = event.payload.log;
        });
      } catch (error) {
        ElMessage.warning(`部署进度监听不可用，将继续部署: ${String(error)}`);
      }
      const result = await api.deploy();
      unlisten?.();
      unlisten = undefined;
      if (result.success && submitted === saveVersion) pendingDeploy.value = false;
      lastDeploy.value = result.success && submitted !== saveVersion ? undefined : result;
      if (result.log) log.value = result.log;
      const hintText = result.hints?.length ? ` ${result.hints[0]}` : "";
      ElMessage({
        type: result.success ? (result.hints?.length ? "warning" : "success") : "error",
        message: `${result.message}${hintText}`,
        duration: result.hints?.length ? 6000 : 3000,
      });
      status.value = result.message;
      await loadEnvironment();
      return result;
    } catch (error) {
      lastDeploy.value = { success: false, message: String(error), log: String(error) };
      status.value = String(error);
      ElMessage.error(String(error));
      return undefined;
    } finally {
      unlisten?.();
      deploying.value = false;
    }
  }

  async function cancelDeploy() {
    if (!deploying.value) return;
    try {
      await api.cancelDeploy();
      if (deploying.value) status.value = "正在取消部署...";
    } catch (error) {
      ElMessage.error(String(error));
    }
  }

  async function installRimeIce(recipe: string) {
    if (mutationBusy.value) return;
    installingRecipe.value = recipe;
    log.value = "正在准备安装器...";
    status.value = `正在安装 ${recipe}...`;
    try {
      const result = await api.installRimeIce(recipe);
      if (result.success) markSaved();
      log.value = result.log;
      ElMessage({
        type: result.success ? "success" : "error",
        message: result.success ? "rime-ice 安装完成" : "rime-ice 安装失败",
      });
      status.value = result.success ? `${recipe} 安装完成` : `${recipe} 安装失败`;
      await loadEnvironment();
      return result;
    } catch (error) {
      log.value = String(error);
      status.value = String(error);
      ElMessage.error(String(error));
      return undefined;
    } finally {
      installingRecipe.value = undefined;
    }
  }

  async function createManualBackup() {
    if (mutationBusy.value) return;
    backingUp.value = true;
    try {
      let note: string | undefined;
      try {
        const { value } = await ElMessageBox.prompt(
          "可选：为这次备份写一句备注，方便以后识别。",
          "创建备份",
          {
            confirmButtonText: "创建",
            cancelButtonText: "取消",
            inputPlaceholder: "例如：改主题前、导入词库后",
            inputValue: "",
          },
        );
        note = value.trim() || undefined;
      } catch {
        return;
      }

      status.value = "正在创建配置备份...";
      try {
        const backup = await api.createBackup(note);
        await loadBackups();
        ElMessage.success(note ? "备份已创建（含备注）" : "备份已创建");
        status.value = `已创建备份：${backup.name}`;
        return backup;
      } catch (error) {
        status.value = String(error);
        ElMessage.error(String(error));
        return undefined;
      }
    } finally {
      backingUp.value = false;
    }
  }

  async function previewBackupEntry(backup: BackupEntry): Promise<ConfigPreview | undefined> {
    try {
      return await api.previewBackup(backup.name);
    } catch (error) {
      ElMessage.error(String(error));
      return undefined;
    }
  }

  async function openBackupDir(backup: BackupEntry) {
    try {
      await api.openBackupDir(backup.name);
    } catch (error) {
      ElMessage.error(String(error));
    }
  }

  async function restoreBackup(backup: BackupEntry) {
    if (mutationBusy.value) return;
    restoringBackup.value = backup.name;
    try {
      try {
        await ElMessageBox.confirm(
          `将恢复备份 ${backup.name} 中的 ${backup.files} 个文件。${backup.scope ?? ""} 恢复前会先为当前配置创建一份安全备份。`,
          "恢复备份",
          {
            confirmButtonText: "恢复",
            cancelButtonText: "取消",
            type: "warning",
          },
        );
      } catch {
        return;
      }

      status.value = `正在恢复备份：${backup.name}`;
      try {
        const result = await api.restoreBackup(backup.name);
        markSaved();
        ElMessage.success("备份已恢复");
        status.value = "备份已恢复";
        await loadEnvironment();
        return result;
      } catch (error) {
        status.value = String(error);
        ElMessage.error(String(error));
        return undefined;
      }
    } finally {
      restoringBackup.value = undefined;
    }
  }

  async function deleteBackupEntry(backup: BackupEntry) {
    if (mutationBusy.value) return;
    deletingBackup.value = backup.name;
    try {
      try {
        await ElMessageBox.confirm(
          `确定删除备份 ${backup.name}（${backup.files} 个文件）？此操作不可恢复。`,
          "删除备份",
          { confirmButtonText: "删除", cancelButtonText: "取消", type: "warning" },
        );
      } catch {
        return;
      }

      try {
        await api.deleteBackup(backup.name);
        await loadBackups();
        ElMessage.success("备份已删除");
      } catch (error) {
        ElMessage.error(String(error));
      }
    } finally {
      deletingBackup.value = undefined;
    }
  }

  async function openKnownPath(command: "open_rime_user_dir" | "open_plum_dir" | "open_sync_dir") {
    try {
      if (command === "open_rime_user_dir") {
        await api.openRimeUserDir();
      } else if (command === "open_sync_dir") {
        await api.openSyncDir();
      } else {
        await api.openPlumDir();
      }
    } catch (error) {
      ElMessage.error(String(error));
    }
  }

  async function restartWeaselServer() {
    if (mutationBusy.value) return;
    restartingServer.value = true;
    status.value = "正在重启小狼毫输入法服务...";
    try {
      const msg = await api.restartWeaselServer();
      ElMessage.success(msg);
      status.value = msg;
    } catch (error) {
      status.value = String(error);
      ElMessage.error(String(error));
    } finally {
      restartingServer.value = false;
    }
  }

  async function syncUserdb() {
    if (mutationBusy.value) return false;
    syncing.value = true;
    status.value = "正在同步 Rime 用户词库...";
    try {
      const msg = await api.syncRime();
      ElMessage.success(msg);
      status.value = msg;
      await loadEnvironment();
      return true;
    } catch (error) {
      status.value = formatInvokeError(error);
      ElMessage.error(status.value);
      return false;
    } finally {
      syncing.value = false;
    }
  }

  async function runSettingsWrite<T>(task: () => Promise<T>): Promise<T> {
    if (mutationBusy.value) throw new Error("请等待当前操作完成后再保存");
    writingSettings.value = true;
    try {
      return await task();
    } finally {
      writingSettings.value = false;
    }
  }

  /** Share the existing mutation gate with migration export, preview and import. */
  async function runMigration<T>(task: () => Promise<T>): Promise<T> {
    if (mutationBusy.value) throw new Error("请等待当前操作完成后再迁移");
    migrationBusy.value = true;
    try {
      return await task();
    } finally {
      migrationBusy.value = false;
    }
  }

  return {
    env,
    scanning,
    scanError,
    backupError,
    loadingBackups,
    detailsLoading,
    status,
    deploying,
    pendingDeploy,
    markSaved,
    lastDeploy,
    installingRecipe,
    log,
    backups,
    backingUp,
    restoringBackup,
    deletingBackup,
    restartingServer,
    syncing,
    migrationBusy,
    runSettingsWrite,
    runMigration,
    hasDeployer,
    mutationBusy,
    loadEnvironment,
    loadBackups,
    loadDictionaryHealth,
    deploy,
    cancelDeploy,
    installRimeIce,
    createManualBackup,
    previewBackupEntry,
    openBackupDir,
    restoreBackup,
    deleteBackupEntry,
    openKnownPath,
    restartWeaselServer,
    syncUserdb,
  };
});
