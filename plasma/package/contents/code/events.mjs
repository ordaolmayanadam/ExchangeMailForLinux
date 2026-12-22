// The app's answer (ListEvents) as the widget shows it. Titles and places were written by other people: they are only
// ever drawn as plain text.
import { addDays, dayKey, fromKey } from "./month.mjs";

/** The events of an answer, without the cancelled and declined ones; null when it is no answer. */
export function parse(text) {
    let answer;
    try {
        answer = JSON.parse(text);
    } catch (e) {
        return null;
    }
    if (!answer || !Array.isArray(answer.events)) return null;
    return answer.events.map(read).filter(e => e !== null).sort((a, b) => b.allDay - a.allDay || a.start - b.start);
}

function read(e) {
    if (!e || typeof e.id !== "string" || typeof e.title !== "string") return null;
    if (e.is_cancelled === true || e.my_response === "declined") return null;
    const start = new Date(e.start), end = new Date(e.end);
    if (isNaN(start) || isNaN(end) || end < start) return null;
    return {
        id: e.id, title: e.title, start, end, allDay: e.all_day === true,
        location: typeof e.location === "string" ? e.location : "",
        status: typeof e.status === "string" ? e.status : "",
        tentative: e.my_response === "tentative" || e.my_response === "not_responded",
    };
}

/** The most days an event is put on, for one without bounds. */
const MOST = 400;

/** The last day an event is on. Its end is not part of it: one that ends at midnight is not on the next day. */
function lastKey(e) {
    return dayKey(e.end > e.start ? new Date(e.end.getTime() - 1) : e.start);
}

/** Whether an event is on a day of `[from, to)`. */
export function within(e, from, to) {
    return dayKey(e.start) < to && lastKey(e) >= from;
}

/** Whether an event began before a day it is on, and goes on after it. */
export function part(e, key) {
    return { before: dayKey(e.start) < key, after: lastKey(e) > key };
}

/** The events of each day, by its key; with `from` and `to` (keys), only of the days from the one up to the other. */
export function byDay(events, from, to) {
    const days = {};
    for (const e of events) {
        const last = lastKey(e);
        let day = from && dayKey(e.start) < from ? fromKey(from) : e.start;
        for (let i = 0; i < MOST; i++, day = addDays(day, 1)) {
            const key = dayKey(day);
            if (key > last || (to && key >= to)) break;
            if (!days[key]) days[key] = [];
            days[key].push(e);
        }
    }
    return days;
}

/** The first meeting that starts within `minutes` from `now`. */
export function next(events, now, minutes) {
    const until = now.getTime() + minutes * 60000;
    return events.filter(e => !e.allDay && e.status !== "free" && e.start > now && e.start.getTime() <= until)
        .reduce((a, b) => (a && a.start <= b.start ? a : b), null);
}
