// Days and months on the local calendar. A day is a Date at its local midnight; its key is "2026-12-22".

const two = n => String(n).padStart(2, "0");

export function dayKey(date) {
    return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

export function fromKey(key) {
    const [y, m, d] = key.split("-").map(Number);
    return new Date(y, m - 1, d);
}

/** Counted on the calendar, not in hours: a day of a clock change has 23 or 25. */
export function addDays(date, days) {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
}

/** The same day of another month, or that month's last one. */
export function addMonths(date, months) {
    const first = new Date(date.getFullYear(), date.getMonth() + months, 1);
    const last = new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate();
    return new Date(first.getFullYear(), first.getMonth(), Math.min(date.getDate(), last));
}

/** The first day of the date's week; `firstDay` 0 is Sunday. */
export function weekStart(date, firstDay) {
    return addDays(date, -((date.getDay() - firstDay + 7) % 7));
}

/** The six weeks that show a month (0 is January). */
export function grid(year, month, firstDay) {
    const start = weekStart(new Date(year, month, 1), firstDay);
    return Array.from({ length: 42 }, (_, i) => {
        const date = addDays(start, i);
        return { date, key: dayKey(date), day: date.getDate(), inMonth: date.getMonth() === month };
    });
}

/** The ISO 8601 week: the one its Thursday is in. */
export function isoWeek(date) {
    const thursday = addDays(weekStart(date, 1), 3);
    const first = weekStart(new Date(thursday.getFullYear(), 0, 4), 1);
    return Math.round((weekStart(date, 1) - first) / (7 * 86400000)) + 1;
}
