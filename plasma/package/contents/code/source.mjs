// Asks the running app for the events of the days shown, and says why there are none. It knows neither D-Bus nor QML:
// `ask(what, args, then)` asks, and `then` gets `{ value }` or `{ error }` (the error's D-Bus name).
import { parse } from "./events.mjs";

export const State = { Absent: "absent", Loading: "loading", Ready: "ready", Off: "off", SignedOut: "signedOut", Offline: "offline" };

const OURS = "io.github.ordaolmayanadam.Postaci.Error.";
/** The bus's own errors that say nothing of what the app allows. */
const UNREACHED = ["NoReply", "Timeout", "TimedOut", "Disconnected", "LimitsExceeded"].map(e => "org.freedesktop.DBus.Error." + e);

export class Source {
    constructor(ask, changed) {
        this.ask = ask;
        this.changed = changed;
        this.present = false;
        this.state = State.Absent;
        this.ranges = [];
        this.known = {}; // the events by range
        this.turn = 0; // an answer to an earlier question is dropped
    }

    /** The events of the ranges wanted, each once. */
    events() {
        const seen = {}, events = [];
        for (const range of this.ranges)
            for (const e of this.known[range.join()] || [])
                if (!seen[e.id]) {
                    seen[e.id] = true;
                    events.push(e);
                }
        return events;
    }

    setPresent(present) {
        if (present === this.present) return;
        this.present = present;
        if (present) this.start();
        else this.end(State.Absent);
    }

    /** The ranges to show, each `[start, end)` as days. */
    want(ranges) {
        if (ranges.join(";") === this.ranges.join(";")) return;
        this.ranges = ranges;
        if (this.present) this.start();
        this.changed();
    }

    /** The app told of a change, or the widget is opened. */
    refresh() {
        const shown = {};
        for (const range of this.ranges) {
            const events = this.known[range.join()];
            if (events) shown[range.join()] = events;
        }
        this.known = shown;
        if (this.present) this.start();
    }

    start() {
        const turn = ++this.turn;
        if (this.state === State.Absent) this.state = State.Loading;
        // The list is given to agents alone too: whether the panel may show it is asked every time.
        this.ask("PanelAllowed", [], answer => {
            if (turn !== this.turn) return;
            if (answer.error) this.end(UNREACHED.includes(answer.error) ? State.Offline : State.Off);
            else if (answer.value !== true) this.end(State.Off);
            else this.list(turn);
        });
    }

    list(turn) {
        let left = this.ranges.length;
        for (const range of this.ranges)
            this.ask("ListEvents", range, answer => {
                if (turn !== this.turn) return;
                const events = answer.error ? null : parse(answer.value);
                if (events === null) {
                    this.end(answer.error === OURS + "Disabled" ? State.Off : answer.error === OURS + "SignedOut" ? State.SignedOut : State.Offline);
                    return;
                }
                this.known[range.join()] = events;
                if (--left === 0) this.state = State.Ready;
                this.changed();
            });
    }

    /** No more answers to what was asked; the events stay only while the server cannot be reached. */
    end(state) {
        this.turn++;
        this.state = state;
        if (state !== State.Offline) this.known = {};
        this.changed();
    }
}
