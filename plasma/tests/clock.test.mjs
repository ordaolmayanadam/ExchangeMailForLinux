import test from "node:test";
import assert from "node:assert/strict";
import { dateFormat, Dates, Hours, timeFormat } from "../package/contents/code/clock.mjs";

test("the time is the system's or as chosen, with seconds when wanted", () => {
    assert.equal(timeFormat(Hours.System, false, "HH:mm"), "HH:mm");
    assert.equal(timeFormat(Hours.System, true, "h:mm Ap"), "h:mm:ss Ap");
    assert.equal(timeFormat(Hours.System, false, "HH:mm:ss"), "HH:mm");
    assert.equal(timeFormat(Hours.System, true, "HH.mm.ss"), "HH.mm:ss");
    assert.equal(timeFormat(Hours.System, false, ""), "HH:mm", "a locale without one");
    assert.equal(timeFormat(Hours.Twelve, true, "HH:mm"), "h:mm:ss AP");
    assert.equal(timeFormat(Hours.TwentyFour, false, "h:mm Ap"), "HH:mm");
});

test("the date is the system's, ISO or one's own", () => {
    const format = (kind, custom = "") => dateFormat(kind, custom, "d.MM.yyyy", "d MMMM yyyy dddd");
    assert.equal(format(Dates.Short), "d.MM.yyyy");
    assert.equal(format(Dates.Long), "d MMMM yyyy dddd");
    assert.equal(format(Dates.Iso), "yyyy-MM-dd");
    assert.equal(format(Dates.Custom, "ddd d MMM"), "ddd d MMM");
    assert.equal(format(Dates.Custom, " "), "d MMMM yyyy dddd", "an empty one would show nothing");
});
