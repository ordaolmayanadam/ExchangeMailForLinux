// How the clock writes itself, as Qt format strings; `system` is the locale's own.

export const Hours = { System: 0, Twelve: 1, TwentyFour: 2 };
export const Dates = { Short: 0, Long: 1, Iso: 2, Custom: 3 };

export function timeFormat(hours, seconds, system) {
    const format = hours === Hours.Twelve ? "h:mm AP" : hours === Hours.TwentyFour ? "HH:mm" : withoutSeconds(system);
    return seconds ? format.replace("mm", "mm:ss") : format;
}

function withoutSeconds(format) {
    const bare = format.replace(/[:.]ss?/, "");
    return /mm/.test(bare) ? bare : "HH:mm";
}

export function dateFormat(kind, custom, systemShort, systemLong) {
    if (kind === Dates.Iso) return "yyyy-MM-dd";
    if (kind === Dates.Custom && custom.trim() !== "") return custom;
    return kind === Dates.Short ? systemShort : systemLong;
}
