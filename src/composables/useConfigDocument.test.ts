import { describe, expect, it, vi } from "vitest";
import { useConfigDocument } from "./useConfigDocument";
import type { FileStatus } from "../types";

const file = (name: string): FileStatus => ({ name, path: name, exists: true });
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => (resolve = done));
  return { promise, resolve };
}

describe("configuration document", () => {
  it("ignores late reads when files are switched quickly", async () => {
    const a = deferred<string>();
    const b = deferred<string>();
    const doc = useConfigDocument((name) => (name === "a" ? a.promise : b.promise), vi.fn());
    const first = doc.load(file("a"));
    const second = doc.load(file("b"));
    b.resolve("B");
    expect(await second).toBe(true);
    a.resolve("A");
    expect(await first).toBe(false);
    expect(doc.selectedFile.value?.name).toBe("b");
    expect(doc.content.value).toBe("B");
  });

  it("keeps the previous file and unsaved contents when a read fails", async () => {
    const write = vi.fn().mockResolvedValue(true);
    const doc = useConfigDocument(async (name) => (name === "a" ? "A" : undefined), write);
    await doc.load(file("a"));
    doc.content.value = "edited A";
    expect(await doc.load(file("b"))).toBe(false);
    expect(doc.selectedFile.value?.name).toBe("a");
    expect(doc.dirty.value).toBe(true);
    await doc.save();
    expect(write).toHaveBeenCalledWith("a", "edited A", { content: "A" });
  });

  it("blocks saves during reads and duplicate saves, retaining edits made during a save", async () => {
    const read = deferred<string>();
    const write = deferred<boolean>();
    const writer = vi.fn(() => write.promise);
    const doc = useConfigDocument(() => read.promise, writer);
    const loading = doc.load(file("a"));
    expect(await doc.save()).toBe(false);
    read.resolve("A");
    await loading;
    doc.content.value = "first edit";
    const saving = doc.save();
    expect(await doc.save()).toBe(false);
    expect(await doc.load(file("b"))).toBe(false);
    doc.content.value = "second edit";
    write.resolve(true);
    expect(await saving).toBe(true);
    expect(doc.dirty.value).toBe(true);
    expect(writer).toHaveBeenCalledExactlyOnceWith("a", "first edit", { content: "A" });
  });

  it("retains dirty state on failed saves and resets busy state on rejected calls", async () => {
    const doc = useConfigDocument(
      async () => "A",
      async () => false,
    );
    await doc.load(file("a"));
    doc.content.value = "edit";
    expect(await doc.save()).toBe(false);
    expect(doc.dirty.value).toBe(true);
    expect(doc.saving.value).toBe(false);
    const broken = useConfigDocument(async () => {
      throw new Error("read failed");
    }, vi.fn());
    await expect(broken.load(file("b"))).rejects.toThrow("read failed");
    expect(broken.loading.value).toBe(false);
  });

  it("does not commit pending reads after the editor is destroyed", async () => {
    const read = deferred<string>();
    const doc = useConfigDocument(() => read.promise, vi.fn());
    const loading = doc.load(file("a"));
    doc.cancelLoad();
    read.resolve("A");
    expect(await loading).toBe(false);
    expect(await doc.load(file("b"))).toBe(false);
    expect(doc.selectedFile.value).toBeNull();
  });

  it("keeps edits made while a replacement is loading and retains the original revision", async () => {
    const pending = deferred<string>();
    const replace = vi.fn();
    const write = vi.fn().mockResolvedValue(true);
    const doc = useConfigDocument(
      vi.fn().mockResolvedValueOnce("A").mockReturnValueOnce(pending.promise),
      write,
      replace,
    );
    await doc.load(file("a"));
    const next = doc.load(file("b"));
    doc.content.value = "edited before B finished";
    pending.resolve("B");
    expect(await next).toBe(false);
    expect(doc.loading.value).toBe(false);
    expect(replace).toHaveBeenCalledExactlyOnceWith(file("a"), "A");
    expect(await doc.save()).toBe(true);
    expect(write).toHaveBeenCalledExactlyOnceWith("a", "edited before B finished", {
      content: "A",
    });
  });

  it("cancels a pending switch when the user reselects their open file", async () => {
    const pending = deferred<string>();
    const replace = vi.fn();
    const doc = useConfigDocument(
      (name) => (name === "b" ? pending.promise : Promise.resolve(name)),
      vi.fn(),
      replace,
    );
    await doc.load(file("a"));
    doc.content.value = "draft";
    const next = doc.load(file("b"));
    doc.cancelRead();
    expect(doc.loading.value).toBe(false);
    pending.resolve("B");
    expect(await next).toBe(false);
    expect(doc.content.value).toBe("draft");
    expect(await doc.load(file("c"))).toBe(true);
    expect(replace.mock.calls).toEqual([
      [file("a"), "a"],
      [file("c"), "c"],
    ]);
  });

  it("replaces editor state only for reads and explicit conflict reloads", async () => {
    const replace = vi.fn();
    const write = vi
      .fn()
      .mockResolvedValueOnce(false)
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce(true)
      .mockResolvedValueOnce({ reload: { content: "external\r\n" } });
    const doc = useConfigDocument(async () => "initial\r\n", write, replace);
    await doc.load(file("a"));
    doc.content.value = "edited\r\n";
    expect(await doc.save()).toBe(false);
    expect(await doc.save()).toBe(false);
    expect(await doc.save()).toBe(true);
    expect(replace).toHaveBeenCalledExactlyOnceWith(file("a"), "initial\r\n");
    doc.content.value = "new edit";
    expect(await doc.save()).toBe(false);
    expect(doc.dirty.value).toBe(false);
    expect(replace).toHaveBeenCalledTimes(2);
    expect(replace).toHaveBeenLastCalledWith(file("a"), "external\r\n");
  });

  it("does not reset the editor when new edits arrive during a conflict reload", async () => {
    const pending = deferred<{ reload: { content: string } }>();
    const replace = vi.fn();
    const doc = useConfigDocument(
      async () => "initial",
      () => pending.promise,
      replace,
    );
    await doc.load(file("a"));
    doc.content.value = "first edit";
    const saving = doc.save();
    doc.content.value = "next edit";
    pending.resolve({ reload: { content: "external" } });
    expect(await saving).toBe(false);
    expect(doc.dirty.value).toBe(true);
    expect(doc.content.value).toBe("next edit");
    expect(replace).toHaveBeenCalledExactlyOnceWith(file("a"), "initial");
  });

  it("does not trigger a replacement or follow-up action after closing during a save", async () => {
    const pending = deferred<boolean>();
    const replace = vi.fn();
    const write = vi.fn(() => pending.promise);
    const doc = useConfigDocument(async () => "initial", write, replace);
    await doc.load(file("a"));
    doc.content.value = "edit";
    const saving = doc.save();
    doc.cancelLoad();
    pending.resolve(true);
    expect(await saving).toBe(false);
    expect(await doc.save()).toBe(false);
    expect(doc.saving.value).toBe(false);
    expect(replace).toHaveBeenCalledTimes(1);
    expect(write).toHaveBeenCalledTimes(1);
  });
});

it("does not permit saving after the first script/config read fails", async () => {
  const write = vi.fn();
  const doc = useConfigDocument(async () => undefined, write);
  expect(await doc.load(file("lua/date.lua"))).toBe(false);
  expect(await doc.save()).toBe(false);
  expect(write).not.toHaveBeenCalled();
});

it("reloads a conflict without claiming the draft was saved", async () => {
  const doc = useConfigDocument(
    async () => "old",
    async () => ({ reload: { content: "external" } }),
  );
  await doc.load(file("a"));
  doc.content.value = "draft";
  expect(await doc.save()).toBe(false);
  expect(doc.content.value).toBe("external");
  expect(doc.dirty.value).toBe(false);
});
