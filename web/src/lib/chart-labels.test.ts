import assert from "node:assert/strict";
import { test } from "node:test";
import {
  barGapPx,
  barWidthPx,
  labelWidthPx,
  pickVisibleLabels,
  planBarLabels,
  slotsPerLabelFor,
} from "./chart-labels.ts";

function spacingOk(set: Set<number>, gap: number): boolean {
  const sorted = [...set].sort((a, b) => a - b);
  return sorted.every((v, i) => i === 0 || v - sorted[i - 1] >= gap);
}

test("no labels for an empty chart", () => {
  assert.equal(pickVisibleLabels(0, 3, null).size, 0);
});

test("every label shows when each bar has room", () => {
  assert.deepEqual([...pickVisibleLabels(4, 1, null)].sort(), [0, 1, 2, 3]);
});

test("labels are always at least slotsPerLabel bars apart", () => {
  for (let count = 1; count <= 40; count++) {
    for (let gap = 1; gap <= 6; gap++) {
      for (const selected of [null, 0, Math.floor(count / 2), count - 1]) {
        const picked = pickVisibleLabels(count, gap, selected);
        assert.ok(spacingOk(picked, gap), `count=${count} gap=${gap} selected=${selected}`);
      }
    }
  }
});

test("the selected bar and the newest bar keep their labels when they fit", () => {
  const picked = pickVisibleLabels(16, 3, 5);
  assert.ok(picked.has(5));
  assert.ok(picked.has(15));
  assert.ok(!picked.has(4) && !picked.has(6));
});

test("the selected bar wins over the newest bar when they collide", () => {
  const picked = pickVisibleLabels(16, 3, 14);
  assert.ok(picked.has(14));
  assert.ok(!picked.has(15));
});

test("an out-of-range selection is ignored", () => {
  const picked = pickVisibleLabels(10, 2, 99);
  assert.ok(picked.has(9));
  assert.ok(spacingOk(picked, 2));
});

test("fractional or tiny gaps behave like one slot", () => {
  assert.equal(pickVisibleLabels(5, 0, null).size, 5);
  assert.equal(pickVisibleLabels(5, 0.4, null).size, 5);
});

test("slotsPerLabelFor scales with chart width", () => {
  assert.equal(slotsPerLabelFor(0, 15, 50), 1);
  assert.equal(slotsPerLabelFor(300, 0, 50), 1);
  assert.equal(slotsPerLabelFor(300, 15, 42), 3);
  assert.equal(slotsPerLabelFor(900, 15, 50), 1);
});

test("slotsPerLabelFor keeps a minimum gap between labels", () => {
  // 20px slots: a 50px label alone needs 3 slots; with the default 8px gap it needs 3, with 12px more it needs 4.
  assert.equal(slotsPerLabelFor(300, 15, 50, 0), 3);
  assert.equal(slotsPerLabelFor(300, 15, 50, 12), 4);
  assert.equal(slotsPerLabelFor(300, 15, 50), 3);
});

test("pickVisibleLabels honours an allowed() veto", () => {
  const picked = pickVisibleLabels(10, 2, 9, (i) => i < 8);
  assert.ok(!picked.has(9) && !picked.has(8));
  assert.ok(picked.has(7));
});

// ---- Pixel-level checks: simulate each printed label as a centred box and test the real gaps. ----

const WIDTHS: Array<[string, number]> = [
  ["desktop 1280", 744],
  ["desktop 1024", 600],
  ["tablet 820", 650],
  ["tablet 720", 560],
  ["mobile 390", 310],
  ["mobile 360", 280],
];

function monthDay(i: number): string {
  const m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][Math.floor(i / 2) % 12];
  return `${m} ${i % 2 === 0 ? 15 : 30}`;
}

function labelsFor(count: number, withYear: boolean): string[] {
  return Array.from({ length: count }, (_, i) => {
    const base = monthDay(i);
    return withYear ? `${base} ’${String(24 + Math.floor(i / 24)).padStart(2, "0")}` : base;
  });
}

function boxes(picked: Set<number>, labels: string[], width: number) {
  const slot = width / labels.length;
  return [...picked]
    .sort((a, b) => a - b)
    .map((i) => {
      const w = labelWidthPx([labels[i]]);
      const c = slot * (i + 0.5);
      return { i, left: c - w / 2, right: c + w / 2 };
    });
}

for (const count of [6, 12, 24, 48, 72, 96]) {
  for (const [name, width] of WIDTHS) {
    for (const withYear of [false, true]) {
      test(`${count} paydays at ${name} (${width}px chart${withYear ? ", multi-year labels" : ""}): labels never overlap or hang off the chart`, () => {
        const labels = labelsFor(count, withYear);
        for (const selected of [null, 0, Math.floor(count / 2), count - 1]) {
          const picked = planBarLabels({ chartWidth: width, labels, selectedIndex: selected });
          assert.ok(picked.size >= 1, "at least one label prints");
          const bs = boxes(picked, labels, width);
          for (let k = 1; k < bs.length; k++) {
            assert.ok(
              bs[k - 1].right + 4 <= bs[k].left,
              `labels ${bs[k - 1].i} and ${bs[k].i} are ${(bs[k].left - bs[k - 1].right).toFixed(1)}px apart (selected=${selected})`,
            );
          }
          for (const b of bs) {
            if (picked.size > 1 || b.i !== count - 1) {
              assert.ok(b.left >= -0.5 && b.right <= width + 0.5, `label ${b.i} stays inside the chart`);
            }
          }
        }
      });
    }
  }
}

test("24 paydays at tablet width print about a third of the labels", () => {
  const picked = planBarLabels({ chartWidth: 650, labels: labelsFor(24, false), selectedIndex: 23 });
  assert.ok(picked.size >= 5 && picked.size <= 10, `got ${picked.size}`);
});

test("6 paydays on desktop print every label", () => {
  const picked = planBarLabels({ chartWidth: 744, labels: labelsFor(6, false), selectedIndex: null });
  assert.equal(picked.size, 6);
});

test("an unmeasured chart (width 0) still thins labels instead of printing them all", () => {
  const picked = planBarLabels({ chartWidth: 0, labels: labelsFor(24, false), selectedIndex: null });
  assert.ok(picked.size < 12);
});

test("an empty chart has no labels", () => {
  assert.equal(planBarLabels({ chartWidth: 600, labels: [], selectedIndex: null }).size, 0);
});

test("bar gap shrinks with density and bars always keep a positive width", () => {
  for (const count of [2, 6, 24, 48, 72, 96]) {
    for (const [, width] of WIDTHS) {
      const gap = barGapPx(width, count);
      const bar = barWidthPx(width, count);
      assert.ok(gap >= 1 && gap <= 12, `gap ${gap}`);
      assert.ok(bar >= 1.5, `${count} bars in ${width}px leave a ${bar.toFixed(2)}px bar`);
      assert.ok(bar * count + gap * (count - 1) <= width + 0.5 || bar === 42, "bars and gaps fit the chart");
    }
  }
  assert.ok(barGapPx(744, 24) > barGapPx(744, 72));
  assert.equal(barGapPx(300, 1), 0);
  assert.equal(barGapPx(0, 24), 0);
});

// ---- Income by Month / Year columns ----

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const monthLabels = (count: number, multiYear: boolean): string[] =>
  Array.from({ length: count }, (_, i) => {
    const m = MONTHS[i % 12];
    return multiYear ? `${m} ’${String(23 + Math.floor(i / 12)).padStart(2, "0")}` : m;
  });

function assertNoOverlap(labels: string[], width: number) {
  for (const selected of [null, 0, Math.floor(labels.length / 2), labels.length - 1]) {
    const picked = planBarLabels({ chartWidth: width, labels, selectedIndex: selected });
    assert.ok(picked.size >= 1);
    const bs = boxes(picked, labels, width);
    for (let k = 1; k < bs.length; k++) assert.ok(bs[k - 1].right + 4 <= bs[k].left, `${labels.length} labels at ${width}px, selected ${selected}`);
    for (const b of bs) if (picked.size > 1) assert.ok(b.left >= -0.5 && b.right <= width + 0.5);
  }
}

test("12 months (single year) at every width: all or thinned labels, never overlapping", () => {
  for (const [, width] of WIDTHS) assertNoOverlap(monthLabels(12, false), width);
  assert.equal(planBarLabels({ chartWidth: 744, labels: monthLabels(12, false), selectedIndex: null }).size, 12);
});

test("48 months over 2023–2026 with ’yy suffix are thinned without overlap at every width", () => {
  const labels = monthLabels(48, true);
  for (const [, width] of WIDTHS) assertNoOverlap(labels, width);
  const mobile = planBarLabels({ chartWidth: 310, labels, selectedIndex: 47 });
  assert.ok(mobile.size < 12, `mobile prints ${mobile.size}`);
  assert.ok(Math.max(...mobile) >= 38, `a label near the latest months still prints (edge-safe), last is ${Math.max(...mobile)}`);
});

test("4 years (2023–2026) print every label at every width", () => {
  const labels = ["2023", "2024", "2025", "2026"];
  for (const [, width] of WIDTHS) {
    assertNoOverlap(labels, width);
    assert.equal(planBarLabels({ chartWidth: width, labels, selectedIndex: null }).size, 4);
  }
});

test("sparse year columns stay capped and keep a roomy gap", () => {
  for (const [, width] of WIDTHS) {
    assert.ok(barGapPx(width, 4) >= 6);
    assert.ok(barWidthPx(width, 4) <= 42);
  }
});
