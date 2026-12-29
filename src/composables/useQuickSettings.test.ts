import { beforeEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useQuickSettings } from "./useQuickSettings";
import { useStudioStore } from "../stores/studio";

const mocks = vi.hoisted(() => ({
  listBackups: vi.fn(),
  getQuickSettings: vi.fn(),
  getSettingsSnapshot: vi.fn(),
  listSchemas: vi.fn(),
  getRimeIceSettings: vi.fn(),
  previewQuickSettings: vi.fn(),
  previewRimeIceSettings: vi.fn(),
  saveQuickSettings: vi.fn(),
  saveRimeIceSettings: vi.fn(),
}));
vi.mock("../api", () => ({ api: mocks }));
vi.mock("element-plus", () => ({ ElMessage: { error: vi.fn() }, ElMessageBox: {} }));

beforeEach(() => {
  vi.resetAllMocks();
  setActivePinia(createPinia());
  mocks.listBackups.mockResolvedValue([]);
  mocks.listSchemas.mockResolvedValue([{ id: "rime_ice" }]);
  mocks.getQuickSettings.mockResolvedValue({
    schema_id: "rime_ice",
    schema_list: ["rime_ice", "luna_pinyin"],
  });
  mocks.getRimeIceSettings.mockResolvedValue({ emoji: true });
  mocks.getSettingsSnapshot.mockImplementation(async () => ({
    quick: await mocks.getQuickSettings(),
    appearance: { font_point: 17, page_size: 5, horizontal: false, back_color: "0x112233" },
  }));
  mocks.previewQuickSettings.mockResolvedValue({ files: [{ name: "default.custom.yaml" }] });
  mocks.previewRimeIceSettings.mockResolvedValue({ files: [{ name: "rime_ice.custom.yaml" }] });
  mocks.saveQuickSettings.mockImplementation(async (config) => config);
  mocks.saveRimeIceSettings.mockImplementation(async (config) => config);
});

it("previews layout edits against the saved theme without submitting appearance fields", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  expect(mocks.getSettingsSnapshot).toHaveBeenCalledOnce();
  expect(state.previewAppearance.value).toMatchObject({
    font_point: 17,
    horizontal: true,
    page_size: 7,
  });
  state.form.page_size = 9;
  state.form.horizontal = false;
  expect(state.previewAppearance.value).toMatchObject({
    back_color: "0x112233",
    horizontal: false,
    page_size: 9,
  });
  expect(await state.document.save()).toBe(true);
  expect(mocks.saveQuickSettings.mock.calls[0][0]).not.toHaveProperty("font_point");
  expect(mocks.saveQuickSettings.mock.calls[0][0]).not.toHaveProperty("appearance");
});

it("saves only the changed settings group and leaves the schema menu to its owner", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  expect(state.hasRimeIce.value).toBe(true);
  expect(state.form.schema_list).toBeUndefined();
  state.iceSettings.emoji = false;
  expect((await state.previewChanges())?.files.map((f) => f.name)).toEqual([
    "rime_ice.custom.yaml",
  ]);
  expect(await state.document.save()).toBe(true);
  expect(mocks.saveRimeIceSettings).toHaveBeenCalledOnce();
  expect(mocks.saveQuickSettings).not.toHaveBeenCalled();
  expect(mocks.previewQuickSettings).not.toHaveBeenCalled();
  state.form.page_size = 9;
  expect(await state.document.save()).toBe(true);
  expect(mocks.saveQuickSettings).toHaveBeenCalledOnce();
  expect(mocks.saveRimeIceSettings).toHaveBeenCalledOnce();
  expect(state.document.dirty.value).toBe(false);
});

it("validates both groups before writing either and releases the busy state on failure", async () => {
  const state = useQuickSettings(() => undefined);
  const studio = useStudioStore();
  await state.document.load();
  state.form.page_size = 9;
  state.iceSettings.emoji = false;
  mocks.previewRimeIceSettings.mockRejectedValueOnce(new Error("请修复 YAML"));
  const request = state.document.save();
  expect(studio.mutationBusy).toBe(true);
  expect(await request).toBe(false);
  expect(studio.mutationBusy).toBe(false);
  expect(mocks.saveQuickSettings).not.toHaveBeenCalled();
  expect(mocks.saveRimeIceSettings).not.toHaveBeenCalled();
  expect(state.error.value).toBe("请修复 YAML");
  expect(state.document.dirty.value).toBe(true);
  expect(state.document.reset()).toBe(true);
  expect(state.form.page_size).toBe(7);
});

it("does not write a backup for unchanged controls or absent Rime Ice", async () => {
  mocks.listSchemas.mockResolvedValue([]);
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  expect(state.hasRimeIce.value).toBe(false);
  await state.document.save();
  expect(mocks.saveQuickSettings).not.toHaveBeenCalled();
  state.form.page_size = 5;
  await state.document.save();
  expect(mocks.saveRimeIceSettings).not.toHaveBeenCalled();
});

it("keeps a later schema switch and layout change when saving a cached page", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.form.page_size = 9;
  mocks.getQuickSettings.mockResolvedValue({
    schema_id: "luna_pinyin",
    schema_list: ["luna_pinyin"],
    horizontal: false,
    page_size: 7,
  });
  await state.previewChanges();
  expect(state.form.schema_id).toBe("rime_ice");
  expect(await state.document.save()).toBe(true);
  expect(mocks.previewQuickSettings.mock.calls[0][0]).toEqual(
    mocks.saveQuickSettings.mock.calls[0][0],
  );
  expect(mocks.saveQuickSettings.mock.calls[0][0]).toMatchObject({
    schema_id: "luna_pinyin",
    horizontal: false,
    page_size: 9,
  });
  expect(state.form.schema_list).toBeUndefined();
  expect(state.form.horizontal).toBe(false);
  expect(state.document.dirty.value).toBe(false);
});

it("refuses to overwrite a conflicting setting and preserves the draft", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.form.page_size = 9;
  mocks.getQuickSettings.mockResolvedValue({ schema_id: "rime_ice", page_size: 5 });
  expect(await state.document.save()).toBe(false);
  expect(state.form.page_size).toBe(9);
  expect(state.document.dirty.value).toBe(true);
  expect(state.error.value).toContain("page_size");
  expect(state.error.value).toContain("候选词数");
  expect(mocks.saveQuickSettings).not.toHaveBeenCalled();
  expect(useStudioStore().mutationBusy).toBe(false);
});

it("keeps a new edit without reverting another page's changes on the next save", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.form.page_size = 9;
  mocks.getQuickSettings.mockResolvedValue({ schema_id: "luna_pinyin", page_size: 7 });
  const pending = state.document.save();
  state.form.page_size = 10;
  expect(await pending).toBe(true);
  expect(state.form).toMatchObject({ schema_id: "luna_pinyin", page_size: 10 });
  expect(state.document.isChanged("quick.schema_id")).toBe(false);
  expect(state.document.isChanged("quick.page_size")).toBe(true);
  mocks.getQuickSettings.mockResolvedValue({ schema_id: "luna_pinyin", page_size: 9 });
  expect(await state.document.save()).toBe(true);
  expect(mocks.saveQuickSettings).toHaveBeenLastCalledWith(
    expect.objectContaining({ schema_id: "luna_pinyin", page_size: 10 }),
  );
  expect(state.document.dirty.value).toBe(false);
});

it("keeps both drafts when the second write fails and the first had a late edit", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.form.page_size = 9;
  state.iceSettings.emoji = false;
  mocks.getQuickSettings.mockResolvedValue({ schema_id: "luna_pinyin", page_size: 7 });
  mocks.saveRimeIceSettings.mockRejectedValueOnce(new Error("只读"));
  const pending = state.document.save();
  state.form.page_size = 10;
  state.iceSettings.fuzzy_pairs = ["z_zh"];
  expect(await pending).toBe(false);
  expect(state.form).toMatchObject({ schema_id: "luna_pinyin", page_size: 10 });
  expect(state.iceSettings).toMatchObject({ emoji: false, fuzzy_pairs: ["z_zh"] });
  expect(state.document.savedSnapshot().quick.page_size).toBe(9);
  expect(state.document.savedSnapshot().ice.emoji).toBe(true);
  expect(state.document.isChanged("quick.schema_id")).toBe(false);
  expect(state.document.isChanged("quick.page_size")).toBe(true);
  expect(state.document.isChanged("ice")).toBe(true);
});

it("reports a partial save and retries just the failed group", async () => {
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.form.page_size = 9;
  state.iceSettings.emoji = false;
  mocks.saveRimeIceSettings.mockRejectedValueOnce(new Error("文件只读"));
  expect(await state.document.save()).toBe(false);
  expect(state.error.value).toContain("文件只读");
  expect(useStudioStore().pendingDeploy).toBe(true);
  expect(state.document.isChanged("quick")).toBe(false);
  expect(state.document.isChanged("ice")).toBe(true);
  expect(await state.document.save()).toBe(true);
  expect(mocks.saveQuickSettings).toHaveBeenCalledOnce();
  expect(mocks.saveRimeIceSettings).toHaveBeenCalledTimes(2);
  expect(state.document.dirty.value).toBe(false);
});

it("counts a master switch and its rules once and reverts only that group", async () => {
  mocks.getRimeIceSettings.mockResolvedValue({
    emoji: true,
    fuzzy_pinyin: false,
    fuzzy_pairs: null,
    typo_rules: null,
  });
  const state = useQuickSettings(() => undefined);
  await state.document.load();
  state.iceSettings.fuzzy_pinyin = true;
  state.iceSettings.fuzzy_pairs = ["c_ch"];
  state.form.horizontal = false;
  const changed = state.changedSettings.value;
  expect(changed.map((i) => i.id)).toEqual(["horizontal", "fuzzy_pinyin"]);
  expect(state.document.resetFields(changed[1].paths)).toBe(true);
  expect(state.iceSettings.fuzzy_pinyin).toBe(false);
  expect(state.iceSettings.fuzzy_pairs).toEqual([]);
  expect(state.changedSettings.value.map((i) => i.id)).toEqual(["horizontal"]);
  state.form.horizontal = true;
  expect(state.document.dirty.value).toBe(false);
  state.iceSettings.typo_rules = [];
  expect(state.document.dirty.value).toBe(false);
});
