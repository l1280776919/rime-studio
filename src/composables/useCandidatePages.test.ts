import { expect, it } from "vitest";
import { ref } from "vue";
import { useCandidatePages } from "./useCandidatePages";

it("keeps the last partial page and moves back to the previous word across the boundary", () => {
  const s = useCandidatePages(
    () => "zhong",
    () => 7,
  );
  expect(s.turn(-1)).toBe(false);
  expect(s.candidates.value).toHaveLength(7);
  expect(s.turn(1)).toBe(true);
  expect(s.candidates.value).toHaveLength(5);
  expect(s.turn(1)).toBe(false);
  s.move(-1);
  expect([s.page.value, s.selected.value]).toEqual([0, 6]);
  s.move(1);
  expect([s.page.value, s.selected.value]).toEqual([1, 0]);
  for (let i = 0; i < 20; ++i) s.move(1);
  expect(s.selected.value).toBe(4);
});

it("resets on sample or count changes, including empty and invalid sizes", () => {
  const input = ref("zhong");
  const size = ref(5);
  const s = useCandidatePages(
    () => input.value,
    () => size.value,
  );
  s.turn(1);
  size.value = 12;
  expect([s.page.value, s.pageCount.value]).toEqual([0, 1]);
  size.value = 0;
  expect(s.candidates.value).toEqual(["中"]);
  s.turn(1);
  input.value = "nihao";
  expect(s.candidates.value).toEqual(["你好"]);
  input.value = "";
  s.move(1);
  expect(s.pageCount.value).toBe(0);
  expect(s.candidates.value).toEqual([]);
  expect(s.turn(1)).toBe(false);
});

it("does not change the dictionary shared by independent previews", () => {
  const emoji = ref(true);
  const a = useCandidatePages(
    () => "wo'men",
    () => 5,
    () => emoji.value,
  );
  const b = useCandidatePages(
    () => "women",
    () => 5,
  );
  expect(a.candidates.value[0]).toBe("我们 😊");
  expect(b.candidates.value[0]).toBe("我们");
  emoji.value = false;
  expect(a.candidates.value[0]).toBe("我们");
});
