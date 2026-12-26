import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { effectScope } from "vue";
import { useSnapshotEntries } from "./useSnapshotEntries";

const read = vi.hoisted(() => vi.fn());
vi.mock("../api", () => ({ api: { listUserdbEntries: read } }));
let scope = effectScope();
const result = { entries: [{ word: "雾凇", code: "wu song", count: 18 }], total: 151 };

beforeEach(() => {
  vi.useFakeTimers();
  scope = effectScope();
  read.mockReset().mockResolvedValue(result);
});
afterEach(() => {
  scope.stop();
  vi.useRealTimers();
});

it("requests a single page for a burst of typing and resets the offset", async () => {
  const browser = scope.run(useSnapshotEntries)!;
  await browser.open("ice.userdb.txt");
  await browser.load(3);
  expect(read).toHaveBeenLastCalledWith("ice.userdb.txt", 50, 100, undefined);
  browser.search("w");
  browser.search("wu");
  browser.search(" wu song ");
  await vi.advanceTimersByTimeAsync(240);
  expect(read).toHaveBeenCalledTimes(3);
  expect(read).toHaveBeenLastCalledWith("ice.userdb.txt", 50, 0, "wu song");
  expect(browser.page.value).toBe(1);
  expect(browser.entries.value).toEqual(result.entries);
  expect(browser.loading.value).toBe(false);
});

it("ignores obsolete responses and errors even before a debounced query starts", async () => {
  const browser = scope.run(useSnapshotEntries)!;
  let reject!: (err: Error) => void;
  read.mockReturnValueOnce(
    new Promise((_, fail) => {
      reject = fail;
    }),
  );
  const previous = browser.open("old.txt");
  browser.search("新词");
  reject(new Error("旧错误"));
  await previous;
  expect(browser.error.value).toBe("");
  expect(browser.loading.value).toBe(true);
  await browser.open("new.txt");
  browser.search("private");
  browser.close();
  await vi.advanceTimersByTimeAsync(500);
  expect(read).toHaveBeenCalledTimes(2);
  expect(browser.query.value).toBe("");
  expect(browser.entries.value).toEqual([]);
});

it("shows recoverable errors and never repopulates a closed snapshot", async () => {
  const browser = scope.run(useSnapshotEntries)!;
  read.mockRejectedValueOnce(new Error("文件已移动"));
  await browser.open("ice.txt");
  expect(browser.error.value).toBe("文件已移动");
  await browser.load();
  expect(browser.error.value).toBe("");
  const pending = browser.load(2);
  scope.stop();
  await pending;
  expect(browser.total.value).toBe(0);
  expect(browser.entries.value).toEqual([]);
});
