import { computed, reactive, ref, shallowRef } from "vue";
import { api } from "../api";
import { editableQuickSettings, quickSettingsCatalog } from "../settings/quickSettingsCatalog";
import { useStudioStore } from "../stores/studio";
import { formatInvokeError } from "../utils/error";
import type {
  AppearanceConfig,
  ConfigPreview,
  QuickSettingsConfig,
  RimeEnvironment,
  RimeIceSettings,
  SchemaInfo,
} from "../types";
import { useErrorHandler } from "./useErrorHandler";
import { mergeSettingEdits, useSettingsDocument } from "./useSettingsDocument";

interface Settings {
  quick: QuickSettingsConfig;
  ice: RimeIceSettings;
}

// The backend uses None for an empty rule list. The form's clear action
// produces [], which has the same meaning in both rule groups.
function editableIce(ice: RimeIceSettings): RimeIceSettings {
  return { ...ice, fuzzy_pairs: ice.fuzzy_pairs ?? [], typo_rules: ice.typo_rules ?? [] };
}

function describe(group: keyof Settings) {
  return (key: string) => {
    const setting = quickSettingsCatalog.find((item) => item.paths.includes(`${group}.${key}`));
    return setting ? `${setting.title} (${key})` : key;
  };
}

export function useQuickSettings(environment: () => RimeEnvironment | undefined) {
  const studio = useStudioStore();
  const { withErrorHandling, error } = useErrorHandler();
  const schemas = ref<SchemaInfo[]>([]);
  const appearance = shallowRef<AppearanceConfig>();
  const form = reactive<QuickSettingsConfig>({
    schema_id: "",
    page_size: 7,
    switch_key: "shift",
    paging_keys: "comma_period",
    navigation_keys: "up_down",
    horizontal: true,
    inline_preedit: true,
  });
  const iceSettings = reactive<RimeIceSettings>({
    emoji: true,
    traditionalization: false,
    ascii_punct: false,
    full_shape: false,
    search_single_char: false,
    fuzzy_pinyin: false,
    traditional_preset: "s2t.json",
    fuzzy_pairs: [],
    typo_correction: false,
    typo_rules: [],
  });
  const hasRimeIce = computed(
    () =>
      schemas.value.some((schema) => schema.id.includes("rime_ice")) ||
      !!environment()?.custom_files.some(
        (file) =>
          file.exists &&
          ["rime_ice.schema.yaml", "rime_ice.dict.yaml", "rime_ice.custom.yaml"].includes(
            file.name,
          ),
      ),
  );

  function snapshot(): Settings {
    return { quick: { ...form }, ice: { ...iceSettings } };
  }

  const document = useSettingsDocument<Settings>(
    snapshot,
    (value) => {
      Object.assign(form, value.quick);
      Object.assign(iceSettings, value.ice);
    },
    () =>
      withErrorHandling(async () => {
        const [settings, schemaList, ice] = await Promise.all([
          api.getSettingsSnapshot(),
          api.listSchemas(),
          api.getRimeIceSettings(),
        ]);
        schemas.value = schemaList;
        appearance.value = settings.appearance;
        return { quick: editableQuickSettings(settings.quick), ice: editableIce(ice) };
      }),
    save,
  );

  function changedGroups() {
    return {
      quick: document.isChanged("quick"),
      ice: hasRimeIce.value && document.isChanged("ice"),
    };
  }

  // Re-check only the affected groups. A cached draft must not undo a more recent
  // schema switch or candidate layout change from the overview or appearance page.
  async function prepare(draft: Settings, changed: ReturnType<typeof changedGroups>) {
    const saved = document.savedSnapshot();
    const [quick, ice] = await Promise.all([
      changed.quick ? api.getQuickSettings() : undefined,
      changed.ice ? api.getRimeIceSettings() : undefined,
    ]);
    return {
      quick: quick
        ? mergeSettingEdits(
            saved.quick,
            draft.quick,
            editableQuickSettings(quick),
            describe("quick"),
          )
        : draft.quick,
      ice: ice
        ? mergeSettingEdits(saved.ice, draft.ice, editableIce(ice), describe("ice"))
        : draft.ice,
    };
  }

  async function preview(
    value: Settings,
    changed: ReturnType<typeof changedGroups>,
  ): Promise<ConfigPreview> {
    const results = await Promise.all([
      changed.quick ? api.previewQuickSettings(value.quick) : undefined,
      changed.ice ? api.previewRimeIceSettings(value.ice) : undefined,
    ]);
    return { files: results.flatMap((result) => result?.files ?? []) };
  }

  function save(draft: Settings): Promise<Settings | undefined> {
    const changed = changedGroups();
    return withErrorHandling(() =>
      studio.runSettingsWrite(async () => {
        const value = await prepare(draft, changed);
        await preview(value, changed);
        const quick = changed.quick
          ? editableQuickSettings(await api.saveQuickSettings(value.quick))
          : value.quick;
        try {
          const ice = changed.ice
            ? editableIce(await api.saveRimeIceSettings(value.ice))
            : value.ice;
          return { quick, ice };
        } catch (reason) {
          if (!changed.quick) throw reason;
          // The first write succeeded. A retry should only write the remaining group.
          const ice = document.savedSnapshot().ice;
          document.acceptSaved({ quick: draft.quick, ice }, { quick, ice });
          studio.markSaved();
          void studio.loadBackups();
          throw new Error(`常规设置已保存，雾凇设置未保存。${formatInvokeError(reason)}`, {
            cause: reason,
          });
        }
      }),
    );
  }

  function previewChanges() {
    const changed = changedGroups();
    const draft = JSON.parse(JSON.stringify(snapshot()));
    return withErrorHandling(async () => preview(await prepare(draft, changed), changed));
  }

  // The appearance is read-only here and must never participate in saving quick settings.
  const previewAppearance = computed(() => ({
    ...appearance.value,
    page_size: form.page_size,
    horizontal: form.horizontal,
    inline_preedit: form.inline_preedit,
  }));

  const changedSettings = computed(() => {
    if (!document.dirty.value) return [];
    return quickSettingsCatalog.filter(
      (item) => (item.group !== "ice" || hasRimeIce.value) && item.paths.some(document.isChanged),
    );
  });

  return {
    form,
    iceSettings,
    schemas,
    hasRimeIce,
    document,
    error,
    previewChanges,
    previewAppearance,
    changedSettings,
  };
}
