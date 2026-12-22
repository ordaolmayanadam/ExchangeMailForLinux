// The widget's window test, run inside the widget (plasma/tests/window.sh puts it there): its clock and its calendar in
// a window, the app's answers changed under it, and a line for each check. With `shots` a picture of each state.
import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import QtTest
import org.kde.kirigami as Kirigami
import org.kde.plasma.workspace.dbus as DBus
import "../code/month.mjs" as Month

Window {
    id: probe

    readonly property string shots: "@SHOTS@"
    property bool all: true
    visible: true
    width: 860
    height: 500
    color: Kirigami.Theme.backgroundColor

    Rectangle {
        id: content
        anchors.fill: parent
        color: probe.color
        ColumnLayout {
            anchors.fill: parent
            spacing: 0
            ClockView { id: clock; Layout.preferredHeight: 44; Layout.alignment: Qt.AlignHCenter }
            CalendarView { id: calendar; Layout.fillWidth: true; Layout.fillHeight: true }
        }
    }

    function report(name, ok, detail) {
        all = all && ok;
        console.warn("SINAMA " + name + ": " + (ok ? "ok" : "FAIL") + " (" + JSON.stringify(detail) + ")");
    }

    function test(member, args, then) {
        const reply = DBus.SessionBus.asyncCall({ service: "io.github.ordaolmayanadam.Test", path: root.path, iface: "io.github.ordaolmayanadam.Test1", member: member,
            signature: args.length ? "(s)" : "", arguments: args });
        reply.finished.connect(() => { const value = String(reply.value); reply.destroy(); if (then) then(value); });
    }

    /** All the text drawn under `item`, with the texts' formats. */
    function texts(item, found = []) {
        if (!item.visible) return found;
        if (item.textFormat !== undefined && item.text !== undefined && item.text !== "") found.push([item.text, item.textFormat]);
        for (const child of item.children) texts(child, found);
        return found;
    }
    function shown(text) { return texts(content.parent).some(t => t[0].includes(text)); }
    /** The first item under `item` that `is` it. */
    function find(item, is) {
        if (is(item)) return item;
        for (const child of item.children) {
            const found = find(child, is);
            if (found) return found;
        }
        return null;
    }
    TestCase { id: input; when: false }
    readonly property var ids: root.events.map(e => e.id).sort().join()

    property int step: 0
    property int waited: 0
    /** Against the app itself (its demo) instead of the made-up one. */
    readonly property bool app: "@APP@" === "app"
    function active() {
        const tasks = windows.item;
        for (let i = 0; tasks && i < tasks.count; i++)
            if (String(tasks.data(tasks.index(i, 0), tasks.appId)).startsWith("io.github.ordaolmayanadam.Postaci") && tasks.data(tasks.index(i, 0), tasks.isActive)) return true;
        return false;
    }
    Loader { id: windows; active: probe.app; source: "Windows.qml" }
    readonly property var steps: app ? appSteps : fakeSteps
    readonly property var appSteps: [
        ["the_apps_events_come", () => {}, () => root.sourceState === "ready" && root.events.length > 0, () => [root.sourceState, root.events.length]],
        ["the_private_event_is_only_a_time", () => {}, () => !root.events.some(e => e.title.includes("Tedarikçi görüşmesi")), () => 0],
        ["the_app_is_behind_at_first", () => probe.requestActivate(), () => !active(), () => 0],
        ["a_click_brings_the_app_to_the_front", () => root.showEvent(root.events[0].id), () => active(), () => 0],
        ["and_a_day_too", () => { probe.requestActivate(); root.showDay(root.todayKey); }, () => active(), () => 0],
    ]
    /** [name, start, whether it is reached, detail]; each waits up to five seconds. */
    readonly property var fakeSteps: [
        ["the_events_come", () => {}, () => ids === "belki,html,ozel,tam,yakin", () => [root.sourceState, ids]],
        ["the_days_events_are_listed", () => {}, () => shown("Haftalık değerlendirme") && shown("Büyük toplantı odası") && !shown("İptal edilen"), () => texts(content.parent).map(t => t[0])],
        ["the_next_meeting_is_in_the_panel", () => {}, () => texts(clock).some(t => t[0].includes("Haftalık")), () => texts(clock)],
        ["what_others_wrote_is_plain_text", () => {}, () => texts(content.parent).filter(t => t[0].includes("<")).length === 2 && texts(content.parent).filter(t => t[0].includes("<")).every(t => t[1] === Text.PlainText), () => texts(content.parent).filter(t => t[0].includes("<"))],
        ["shot:gun", () => {}, () => true, () => 0],
        ["a_change_in_the_app_is_read", () => test("Set", ["more"]), () => root.changes === null || ids.includes("yeni"), () => [root.changes !== null, ids]],
        ["a_click_opens_the_event", () => test("Asked", [], () => root.showEvent("yakin")), () => { if (waited % 5 === 0) test("Asked", [], v => { if (v !== "[]") seen = v; }); return seen.includes('["ShowEvent", "yakin", ""]'); }, () => seen],
        ["another_month_is_asked", () => { root.selected = Month.addMonths(root.selected, 3); }, () => root.sourceState === "ready" && root.source.ranges.length === 2, () => root.source.ranges],
        ["the_next_meeting_stays_in_another_month", () => {}, () => root.nextMeeting !== null, () => 0],
        ["holidays_show", () => { root.selected = new Date(new Date().getFullYear(), 9, 29); }, () => shown("Cumhuriyet Bayramı") && calendar.holidays.of(root.selected).length === 1, () => calendar.holidays.of(root.selected)],
        ["shot:tatil", () => {}, () => true, () => 0],
        ["the_mouse_picks_a_day_and_the_keyboard_goes_on", () => {
            root.selected = new Date(2026, 11, 15);
            Qt.callLater(() => {
                const cell = find(calendar, c => c.day !== undefined && c.day.key === "2026-12-30");
                input.mouseClick(cell);
                for (const key of [Qt.Key_Right, Qt.Key_Down, Qt.Key_Left, Qt.Key_PageDown]) input.keyClick(key);
            });
        }, () => Month.dayKey(root.selected) === "2027-02-06", () => Month.dayKey(root.selected)],
        ["a_click_on_the_list_opens_the_event", () => { root.selected = Month.fromKey(root.todayKey); seen = ""; test("Asked", []); }, () => {
            if (waited === 5) input.mouseClick(find(calendar, c => c.modelData !== undefined && c.modelData.id === "yakin"));
            if (waited > 5 && waited % 5 === 0) test("Asked", [], v => { if (v.includes("Show")) seen = v; });
            return seen.includes('["ShowEvent", "yakin", ""]');
        }, () => seen],
        ["an_unreachable_server_keeps_the_events", () => { root.selected = Month.fromKey(root.todayKey); test("Set", ["Offline"], () => root.source.refresh()); }, () => root.sourceState === "offline" && root.events.length > 0 && shown(root.t.offline), () => [root.sourceState, ids]],
        ["a_broken_answer_does_too", () => test("Set", ["broken"], () => root.source.refresh()), () => root.sourceState === "offline" && root.events.length > 0, () => root.sourceState],
        ["signed_out_shows_nothing", () => test("Set", ["SignedOut"], () => root.source.refresh()), () => root.events.length === 0 && shown(root.t.signedOut), () => [root.sourceState, ids]],
        ["turned_off_says_where_to_turn_it_on", () => test("Set", ["off"], () => root.source.refresh()), () => root.sourceState === "off" && root.events.length === 0 && shown(root.t.off) && root.nextMeeting === null, () => [root.sourceState, ids]],
        ["shot:kapali", () => {}, () => true, () => 0],
        ["turned_on_they_are_back", () => test("Set", ["on"], () => root.source.refresh()), () => root.events.length === 5, () => ids],
        ["without_the_app_it_is_a_clock", () => test("Leave", []), () => root.sourceState === "absent" && root.events.length === 0 && shown(root.t.absent) && shown(root.timeText), () => [root.sourceState, ids]],
        ["shot:postaci-yok", () => {}, () => true, () => 0],
        ["it_comes_back_with_the_app", () => test("Return", []), () => root.events.length === 5, () => [root.sourceState, ids]],
        ["the_settings_open", () => { for (const name of ["ConfigAppearance.qml", "ConfigCalendar.qml"]) pages.push(Qt.createComponent(name)); pages = pages; },
            () => pages.length === 2 && pages.every(p => p.status === Component.Ready && p.createObject(null) !== null), () => pages.map(p => p.errorString())],
        ["shot:hafta-koyu", () => { root.cfg.weekNumbers = true; root.cfg.showSeconds = true; root.cfg.datePosition = 1; }, () => waited > 3, () => 0],
    ]
    property string seen: ""
    property var pages: []

    Timer {
        interval: 100
        repeat: true
        running: true
        onTriggered: {
            if (probe.step >= probe.steps.length) {
                console.warn("SINAMA bitti: " + (probe.all ? "ok" : "FAIL"));
                stop();
                return;
            }
            const [name, start, reached, detail] = probe.steps[probe.step];
            if (probe.waited++ === 0) start();
            const ok = probe.waited > 1 && reached();
            if (!ok && probe.waited < 50) return;
            if (name.startsWith("shot:")) {
                if (probe.shots !== "") {
                    stop();
                    content.grabToImage(result => { result.saveToFile(probe.shots + "/" + name.slice(5) + ".png"); start_(); });
                }
            } else probe.report(name, ok, detail());
            probe.step++;
            probe.waited = 0;
        }
        function start_() { start(); }
    }
}
