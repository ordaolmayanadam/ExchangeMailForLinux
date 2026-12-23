import test from "node:test";
import assert from "node:assert/strict";
import { addDays, addMonths, dayKey, fromKey, grid, isoWeek, weekStart } from "../package/contents/code/month.mjs";

const key = (y, m, d) => dayKey(new Date(y, m - 1, d));

test("a month is six weeks from its first week's first day", () => {
    const days = grid(2026, 11, 1); // December 2026 starts on a Tuesday
    assert.equal(days.length, 42);
    assert.deepEqual([days[0].key, days[1].key, days[41].key], ["2026-11-30", "2026-12-01", "2027-01-10"]);
    assert.deepEqual([days[0].inMonth, days[1].inMonth, days[31].inMonth, days[32].inMonth], [false, true, true, false]);
    assert.equal(grid(2026, 11, 0)[0].key, "2026-11-29");
    // A month that starts on the week's first day starts the grid.
    assert.equal(grid(2026, 5, 1)[0].key, "2026-06-01");
});

test("days are counted on the calendar, also across a clock change", () => {
    for (const [y, m, d] of [[2026, 3, 28], [2026, 10, 24], [2026, 12, 31]]) {
        let day = new Date(y, m - 1, d);
        const seen = new Set();
        for (let i = 0; i < 5; i++) { seen.add(dayKey(day)); day = addDays(day, 1); }
        assert.equal(seen.size, 5);
    }
    assert.equal(new Set(grid(2026, 9, 1).map(d => d.key)).size, 42);
});

test("another month keeps the day, or its last one", () => {
    assert.equal(dayKey(addMonths(new Date(2026, 0, 31), 1)), "2026-02-28");
    assert.equal(dayKey(addMonths(new Date(2026, 11, 22), 1)), "2027-01-22");
    assert.equal(dayKey(addMonths(new Date(2026, 0, 15), -1)), "2025-12-15");
    assert.equal(dayKey(addMonths(new Date(2028, 1, 29), 12)), "2029-02-28");
});

test("weeks have their ISO number", () => {
    const week = (y, m, d) => isoWeek(new Date(y, m - 1, d));
    assert.deepEqual([week(2026, 1, 1), week(2026, 12, 22), week(2027, 1, 1), week(2027, 1, 4)], [1, 52, 53, 1]);
});

test("a week starts where it is told", () => {
    assert.equal(dayKey(weekStart(new Date(2026, 11, 22), 1)), "2026-12-21");
    assert.equal(dayKey(weekStart(new Date(2026, 11, 22), 0)), "2026-12-20");
    assert.equal(dayKey(weekStart(new Date(2026, 11, 22), 6)), "2026-12-19");
});

test("a day is its noon, which every day has", () => {
    // Where the clock change skips midnight, Qt puts a day's midnight on the day before (Node does not).
    assert.equal(fromKey("2026-12-22").getTime(), new Date(2026, 11, 22, 12).getTime());
    assert.equal(addDays(new Date(2026, 11, 22, 23, 59), 1).getHours(), 12);
    assert.equal(addMonths(new Date(2026, 11, 22), 1).getHours(), 12);
    assert.equal(key(2026, 1, 5), "2026-01-05");
});
