// Asks the running app for the events of the days shown, and says why there are none. It knows neither D-Bus nor QML:
// `ask(what, args, then)` asks, and `then` gets `{ value }` or `{ error }` (the error's D-Bus name).
import { parse, within } from "./events.mjs";

export const State = { Absent: "absent", Loading: "loading", Ready: "ready", Off: "off", SignedOut: "signedOut", Offline: "offline" };

const OURS = "io.github.ordaolmayanadam.Postaci.Error.";
/** The bus's own errors that say nothing of what the app allows. */
const UNREACHED = ["NoReply", "Timeout", "TimedOut", "Disconnected", "LimitsExceeded"].map(e => "org.freedesktop.DBus.Error." + e);

/** Of so many polls one reads the events, the others only ask whether they may still be shown. */
const POLLS = 5;

export class Source {
    constructor(ask, changed) {
        this.ask = ask;
        this.changed = changed;
        this.present = false;
        this.state = State.Absent;
        this.ranges = [];
        this.known = {}; // the events by range
        this.polls = 0;
        this.reading = false; // events are on their way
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
        if (!present) {
            this.end(State.Absent);
            return;
        }
        this.state = State.Loading;
        this.start();
        this.changed();
    }

    /** The ranges to show, each `[start, end)` as days. */
    want(ranges) {
        if (ranges.join(";") === this.ranges.join(";")) return;
        this.ranges = ranges;
        // What a longer range has of a shorter one is known already (today's days are within this month's).
        for (const range of ranges) {
            const key = range.join();
            const longer = Object.keys(this.known).map(k => k.split(",")).find(k => k[0] <= range[0] && k[1] >= range[1]);
            if (!this.known[key] && longer) this.known[key] = this.known[longer.join()].filter(e => within(e, range[0], range[1]));
        }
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

    /** Every minute where the app's word of a change cannot be heard. */
    poll() {
        if (++this.polls >= POLLS) this.refresh();
        else if (this.present && !this.reading) this.start(this.state === State.Ready);
    }

    /** Asks the permission, and then the events unless `only` the permission is wanted. */
    start(only) {
        const turn = ++this.turn;
        if (!only) {
            this.polls = 0;
            this.reading = true;
        }
        // The list is given to agents alone too: whether the panel may show it is asked every time.
        this.ask("PanelAllowed", [], answer => {
            if (turn !== this.turn) return;
            if (answer.error) this.end(UNREACHED.includes(answer.error) ? State.Offline : State.Off);
            else if (answer.value !== true) this.end(State.Off);
            else if (!only) {
                // What is shown stays while it is read again; a reason for showing nothing does not.
                if (this.state !== State.Ready && this.state !== State.Offline) {
                    this.state = State.Loading;
                    this.changed();
                }
                this.list(turn);
            }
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
                if (--left === 0) {
                    this.state = State.Ready;
                    this.reading = false;
                }
                this.changed();
            });
    }

    /** No more answers to what was asked; the events stay only while the server cannot be reached. */
    end(state) {
        this.turn++;
        this.reading = false;
        this.state = state;
        if (state !== State.Offline) this.known = {};
        this.changed();
    }
}
