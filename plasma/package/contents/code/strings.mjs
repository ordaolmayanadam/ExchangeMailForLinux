// The widget's texts, in the language its dates are written in: a desktop in English with Turkish dates would otherwise
// show both at once. Turkish or English.

const tr = {
    today: "Bugün", previousMonth: "Önceki ay", nextMonth: "Sonraki ay", allDay: "Tüm gün", nothing: "Etkinlik yok",
    week: "Hafta", events: "%1 etkinlik", continues: "sürüyor",
    absent: "Postacı açık değil", start: "Postacı'yı aç", loading: "Etkinlikler okunuyor…",
    off: "Etkinlikleri görmek için Postacı'da Ayarlar › Takvim › Panelde göster'i açın.",
    signedOut: "Postacı'da oturum açılmamış.", offline: "Exchange'e ulaşılamıyor; son bilinenler gösteriliyor.",
    openInApp: "Postacı'da aç", openDay: "Bu günü Postacı'da aç",
    appearance: "Görünüm", calendar: "Takvim",
    time: "Saat:", hours: ["Sistemin biçimi", "12 saat", "24 saat"], seconds: "Saniyeyi göster",
    date: "Tarih:", showDate: "Tarihi göster", datePosition: ["Saatin yanında", "Saatin altında"],
    dateFormat: "Tarih biçimi:", dateFormats: ["Kısa", "Uzun", "ISO (2026-12-22)", "Özel"], customHint: "ör. ddd d MMM",
    font: "Yazı tipi:", autoFont: "Kendiliğinden", bold: "Kalınlık:", weights: ["Normal", "Orta", "Yarı kalın", "Kalın"], size: "Boyut:",
    firstDay: "Haftanın ilk günü:", systemDay: "Sistemin", weekNumbers: "Hafta numaralarını göster",
    holidays: "Tatilleri ve özel günleri göster", holidaysHint: "Bölgeler, Plasma'nın dijital saatinde seçilenlerdir.",
    next: "Sıradaki toplantı:", nextModes: ["Başlığıyla", "Yalnız saatiyle", "Gösterme"],
    nextHint: "Başlık, ekran paylaşırken de panelde görünür.", nextMinutes: "Ne kadar önce:", minutes: "%1 dakika",
};

const en = {
    today: "Today", previousMonth: "Previous month", nextMonth: "Next month", allDay: "All day", nothing: "No events",
    week: "Week", events: "%1 events", continues: "continues",
    absent: "Postacı is not running", start: "Open Postacı", loading: "Reading the events…",
    off: "To see your events, turn on Settings › Calendar › Show in the panel in Postacı.",
    signedOut: "Postacı is not signed in.", offline: "Exchange cannot be reached; showing what was last known.",
    openInApp: "Open in Postacı", openDay: "Open this day in Postacı",
    appearance: "Appearance", calendar: "Calendar",
    time: "Time:", hours: ["The system's format", "12-hour", "24-hour"], seconds: "Show seconds",
    date: "Date:", showDate: "Show the date", datePosition: ["Beside the time", "Below the time"],
    dateFormat: "Date format:", dateFormats: ["Short", "Long", "ISO (2026-12-22)", "Custom"], customHint: "e.g. ddd d MMM",
    font: "Font:", autoFont: "Automatic", bold: "Weight:", weights: ["Normal", "Medium", "Semibold", "Bold"], size: "Size:",
    firstDay: "First day of the week:", systemDay: "The system's", weekNumbers: "Show week numbers",
    holidays: "Show holidays and special days", holidaysHint: "The regions are those chosen in Plasma's digital clock.",
    next: "Next meeting:", nextModes: ["With its title", "Only its time", "Do not show"],
    nextHint: "The title is also seen in the panel while you share your screen.", nextMinutes: "How long before:", minutes: "%1 minutes",
};

/** The texts beside dates that call the first month `january`. */
export function strings(january) {
    return january === "Ocak" ? tr : en;
}
