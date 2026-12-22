import test from "node:test";
import assert from "node:assert/strict";
import { byDay, next, parse, part } from "../package/contents/code/events.mjs";

const iso = (y, m, d, h = 0, min = 0) => new Date(y, m - 1, d, h, min).toISOString();
const event = (id, start, end, more = {}) => ({
    id, title: id, start, end, all_day: false, location: "", status: "busy", my_response: "accepted",
    is_meeting: true, is_recurring: false, is_cancelled: false, is_private: false, ...more,
});
const read = (...events) => parse(JSON.stringify({ events, truncated: false }));
const days = events => Object.fromEntries(Object.entries(byDay(events)).map(([k, v]) => [k, v.map(e => e.id)]));

test("events go to their days, in order, whole days first", () => {
    const events = read(
        event("b", iso(2026, 12, 22, 14), iso(2026, 12, 22, 15)),
        event("a", iso(2026, 12, 22, 9), iso(2026, 12, 22, 10)),
        event("tam", iso(2026, 12, 22), iso(2026, 12, 23), { all_day: true }),
    );
    assert.deepEqual(days(events), { "2026-12-22": ["tam", "a", "b"] });
});

test("the end is not part of an event", () => {
    assert.deepEqual(days(read(event("gece", iso(2026, 12, 22, 22), iso(2026, 12, 23)))), { "2026-12-22": ["gece"] });
    assert.deepEqual(days(read(event("tam", iso(2026, 12, 22), iso(2026, 12, 23), { all_day: true }))), { "2026-12-22": ["tam"] });
    // One without a length still has its day.
    assert.deepEqual(days(read(event("an", iso(2026, 12, 22), iso(2026, 12, 22)))), { "2026-12-22": ["an"] });
});

test("an event over days is on each, also over a clock change", () => {
    assert.deepEqual(Object.keys(days(read(event("g", iso(2026, 10, 24, 23), iso(2026, 10, 26, 1))))), ["2026-10-24", "2026-10-25", "2026-10-26"]);
    assert.deepEqual(Object.keys(days(read(event("g", iso(2026, 3, 28), iso(2026, 3, 31), { all_day: true })))), ["2026-03-28", "2026-03-29", "2026-03-30"]);
});

test("cancelled and declined ones are left out", () => {
    assert.deepEqual(read(
        event("iptal", iso(2026, 12, 22, 9), iso(2026, 12, 22, 10), { is_cancelled: true }),
        event("ret", iso(2026, 12, 22, 9), iso(2026, 12, 22, 10), { my_response: "declined" }),
        event("kal", iso(2026, 12, 22, 9), iso(2026, 12, 22, 10)),
    ).map(e => e.id), ["kal"]);
});

test("a broken event is left out alone, a broken answer is none", () => {
    const good = event("iyi", iso(2026, 12, 22, 9), iso(2026, 12, 22, 10));
    const broken = [null, 7, {}, { ...good, start: "yarın" }, { ...good, id: 5 }, { ...good, end: iso(2026, 12, 21) }, { ...good, title: undefined }];
    assert.deepEqual(read(...broken, good).map(e => e.id), ["iyi"]);
    for (const text of ["", "x", "[]", "null", "{}", '{"events":5}', undefined]) assert.equal(parse(text), null, String(text));
    // A place that is no text is no place.
    assert.equal(read({ ...good, location: { a: 1 } })[0].location, "");
});

test("a years long event does not fill the memory", () => {
    const long = read(event("uzun", iso(1999, 1, 1), iso(2099, 1, 1)));
    const shown = byDay(long, "2026-12-01", "2026-12-04");
    assert.deepEqual(Object.keys(shown), ["2026-12-01", "2026-12-02", "2026-12-03"]);
});

test("an event over days says which part of it a day has", () => {
    const [e] = read(event("g", iso(2026, 12, 22, 14), iso(2026, 12, 24, 10)));
    assert.deepEqual(["2026-12-22", "2026-12-23", "2026-12-24"].map(k => part(e, k)), [
        { before: false, after: true }, { before: true, after: true }, { before: true, after: false }]);
    const [night] = read(event("gece", iso(2026, 12, 22, 22), iso(2026, 12, 23)));
    assert.deepEqual(part(night, "2026-12-22"), { before: false, after: false }, "it ends with the day");
});

test("the next meeting is the first that starts within the time, not one that runs", () => {
    const now = new Date(2026, 11, 22, 13, 40);
    const at = (h, m, more) => event(`${h}:${m}`, iso(2026, 12, 22, h, m), iso(2026, 12, 22, h + 1, m), more);
    const id = (minutes, ...events) => next(read(...events), now, minutes)?.id ?? null;
    assert.equal(id(30, at(15, 0), at(14, 0), at(13, 30)), "14:0");
    assert.equal(id(10, at(14, 0)), null);
    assert.equal(id(20, at(14, 0)), "14:0", "exactly then");
    assert.equal(id(30, at(14, 0, { all_day: true }), at(14, 0, { status: "free" })), null);
    assert.equal(id(30, at(13, 40)), null, "it has begun");
});
