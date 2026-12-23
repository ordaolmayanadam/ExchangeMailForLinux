import test from "node:test";
import assert from "node:assert/strict";
import { Source, State } from "../package/contents/code/source.mjs";

const at = h => new Date(2026, 11, 22, h).toISOString();
const list = (...ids) => JSON.stringify({ events: ids.map((id, i) => ({ id, title: id, start: at(9 + i), end: at(10 + i) })) });
const DEC = ["2026-11-30", "2027-01-11"], JAN = ["2026-12-28", "2027-02-08"], NOW = ["2026-12-22", "2026-12-24"];

/** The bus with the app at its other end: every question waits in `asked` until the test answers it. */
function setup(present = true) {
    const asked = [];
    let changes = 0;
    const source = new Source((what, args, then) => asked.push({ what, args, then }), () => changes++);
    const answer = (value, error = "") => {
        assert.ok(asked.length, "something was asked");
        asked.shift().then(error === "" ? { value } : { error });
    };
    source.want([DEC]);
    if (present) source.setPresent(true);
    return { source, asked, answer, ids: () => source.events().map(e => e.id), changes: () => changes };
}
const E = "io.github.ordaolmayanadam.Postaci.Error.";

test("nothing is asked while the app is not there", () => {
    const { source, asked } = setup(false);
    source.refresh();
    assert.equal(asked.length, 0);
    assert.equal(source.state, State.Absent);
});

test("the permission is asked before every list", () => {
    const { source, asked, answer, ids } = setup();
    assert.equal(asked[0].what, "PanelAllowed");
    answer(true);
    assert.deepEqual([asked[0].what, asked[0].args], ["ListEvents", DEC]);
    answer(list("a", "b"));
    assert.deepEqual([source.state, ids()], [State.Ready, ["a", "b"]]);
    source.refresh();
    assert.equal(asked[0].what, "PanelAllowed");
    answer(false);
    assert.equal(asked.length, 0, "the list is not asked, though agents would get it");
    assert.deepEqual([source.state, ids()], [State.Off, []]);
});

test("an app from before the panel counts as off", () => {
    const { source, answer } = setup();
    answer(null, "org.freedesktop.DBus.Error.UnknownProperty");
    assert.equal(source.state, State.Off);
});

test("what ended takes the events away, what cannot be reached does not", () => {
    for (const [error, state, left] of [
        [E + "Disabled", State.Off, []], [E + "SignedOut", State.SignedOut, []],
        [E + "Offline", State.Offline, ["a"]], ["org.freedesktop.DBus.Error.NoReply", State.Offline, ["a"]],
    ]) {
        const { source, answer, ids } = setup();
        answer(true); answer(list("a"));
        source.refresh();
        answer(true); answer(null, error);
        assert.deepEqual([source.state, ids()], [state, left], error);
    }
    // No answer to the first question either.
    const { source, answer, ids } = setup();
    answer(true); answer(list("a"));
    source.refresh();
    answer(null, "org.freedesktop.DBus.Error.NoReply");
    assert.deepEqual([source.state, ids()], [State.Offline, ["a"]]);
});

test("a broken answer keeps what was known", () => {
    const { source, answer, ids } = setup();
    answer(true); answer(list("a"));
    source.refresh();
    answer(true); answer("<html>");
    assert.deepEqual([source.state, ids()], [State.Offline, ["a"]]);
});

test("the app going away takes the events, also an answer under way", () => {
    const { source, asked, answer, ids } = setup();
    answer(true); answer(list("a"));
    source.refresh();
    answer(true);
    const late = asked.shift();
    source.setPresent(false);
    assert.deepEqual([source.state, ids()], [State.Absent, []]);
    late.then({ value: list("eski") });
    assert.deepEqual([source.state, ids()], [State.Absent, []]);
    source.setPresent(true);
    assert.equal(asked[0].what, "PanelAllowed", "back again: asked at once");
});

test("an answer from before a change is dropped", () => {
    const { source, asked, answer, ids } = setup();
    answer(true);
    const old = asked.shift();
    source.refresh();
    old.then({ value: list("eski") });
    assert.deepEqual(ids(), []);
    answer(true); answer(list("yeni"));
    assert.deepEqual(ids(), ["yeni"]);
});

test("each range is asked, an event in two of them is there once", () => {
    const { source, asked, answer, ids } = setup();
    source.want([JAN, NOW]);
    asked.shift(); // of the first want
    answer(true);
    assert.deepEqual(asked.map(a => a.args), [JAN, NOW]);
    answer(list("a", "b"));
    answer(list("b"));
    assert.deepEqual(ids(), ["a", "b"]);
});

test("another month shows what is known of it until it is read again", () => {
    const { source, asked, answer, ids } = setup();
    answer(true); answer(list("aralık"));
    source.want([JAN]);
    assert.deepEqual(ids(), [], "nothing of the other month");
    answer(true); answer(list("ocak"));
    source.want([DEC]);
    assert.deepEqual(ids(), ["aralık"]);
    asked.length = 0;
    source.want([DEC]);
    assert.equal(asked.length, 0, "the same is not asked again");
    // After a change, what is not shown is out of date.
    source.refresh();
    answer(true); answer(list("aralık"));
    source.want([JAN]);
    assert.deepEqual(ids(), []);
});

test("the widget is told that the events are being read", () => {
    const { source, asked, answer, changes } = setup(false);
    const absent = changes();
    source.setPresent(true);
    assert.ok(changes() > absent, "the app is there");
    assert.equal(source.state, State.Loading);
    answer(false);
    source.refresh();
    assert.equal(source.state, State.Off, "still, until the app says otherwise");
    const before = changes();
    answer(true);
    assert.deepEqual([source.state, changes() > before], [State.Loading, true]);
    answer(list("a"));
    source.refresh(); answer(true);
    assert.equal(source.state, State.Ready, "read again behind what is shown");
    assert.equal(asked.length, 1);
});

test("a day within a month that is known needs no answer of its own", () => {
    const { source, answer, ids } = setup();
    answer(true); answer(list("bugün"));
    source.want([JAN, NOW]);
    assert.deepEqual(ids(), ["bugün"], "from December's answer");
    answer(true); answer(null, E + "Offline");
    assert.deepEqual([source.state, ids()], [State.Offline, ["bugün"]]);
    source.want([JAN, ["2026-12-23", "2026-12-25"]]);
    assert.deepEqual(ids(), [], "not of that day");
});

test("without word of changes the permission is asked often and the events seldom", () => {
    const { source, asked, answer, ids } = setup();
    answer(true); answer(list("a"));
    for (let i = 1; i < 5; i++) {
        source.poll();
        assert.equal(asked[0].what, "PanelAllowed");
        answer(true);
        assert.equal(asked.length, 0, `poll ${i}`);
        assert.equal(source.state, State.Ready);
    }
    source.poll();
    answer(true);
    assert.equal(asked[0].what, "ListEvents", "the fifth");
    answer(list("b"));
    source.poll(); answer(false);
    assert.deepEqual([source.state, ids()], [State.Off, []]);
    source.poll(); answer(true);
    assert.equal(asked[0].what, "ListEvents", "allowed again: at once");
});

test("a poll does not drop the events on their way", () => {
    const { source, answer, ids } = setup();
    answer(true); answer(list("a"));
    source.want([JAN]);
    source.poll();
    answer(true);
    source.poll();
    answer(list("ocak"));
    assert.deepEqual([source.state, ids()], [State.Ready, ["ocak"]]);
});

test("the widget is told of every change", () => {
    const { source, answer, changes } = setup();
    const before = changes();
    answer(true); answer(list("a"));
    assert.ok(changes() > before);
    const after = changes();
    source.setPresent(false);
    assert.ok(changes() > after);
});
