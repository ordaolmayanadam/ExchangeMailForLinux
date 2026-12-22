// The clock with a calendar of the events of Postacı. What to ask and how to show it is decided in ../code (tested with
// Node); here are the clock, the session bus and the windows.
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.plasmoid
import org.kde.plasma.workspace.dbus as DBus
import "../code/clock.mjs" as Clock
import "../code/events.mjs" as Events
import "../code/month.mjs" as Month
import "../code/source.mjs" as Source
import "../code/strings.mjs" as Strings

PlasmoidItem {
    id: root

    readonly property var cfg: Plasmoid.configuration
    readonly property var t: Strings.strings(Qt.locale().standaloneMonthName(0))
    readonly property int firstDay: cfg.firstDayOfWeek >= 0 ? cfg.firstDayOfWeek : Qt.locale().firstDayOfWeek % 7

    property date now: new Date()
    readonly property string todayKey: Month.dayKey(now)
    /** The day looked at; its month is the one shown. */
    property date selected: Month.fromKey(todayKey)
    readonly property var days: Month.grid(selected.getFullYear(), selected.getMonth(), firstDay)

    property var source: null
    property string sourceState: Source.State.Absent
    property var events: []
    readonly property var eventsByDay: Events.byDay(events, days[0].key, Month.dayKey(Month.addDays(days[41].date, 1)))
    readonly property var nextMeeting: cfg.nextMeeting === 2 ? null : Events.next(events, now, cfg.nextMinutes)

    readonly property string timeFormat: Clock.timeFormat(cfg.hours, false, Qt.locale().timeFormat(Locale.ShortFormat))
    readonly property string timeText: Qt.locale().toString(now, Clock.timeFormat(cfg.hours, cfg.showSeconds, Qt.locale().timeFormat(Locale.ShortFormat)))
    readonly property string dateText: Qt.locale().toString(now, Clock.dateFormat(cfg.dateFormat, cfg.customDate,
        Qt.locale().dateFormat(Locale.ShortFormat), Qt.locale().dateFormat(Locale.LongFormat)))

    function time(date) {
        return Qt.locale().toString(date, timeFormat);
    }

    Plasmoid.icon: "office-calendar"
    Plasmoid.backgroundHints: PlasmaCore.Types.DefaultBackground
    // In a panel the clock; on the desktop the calendar, once there is room.
    switchWidth: Kirigami.Units.gridUnit * 24
    switchHeight: Kirigami.Units.gridUnit * 14
    compactRepresentation: ClockView {}
    fullRepresentation: CalendarView {}
    toolTipMainText: Qt.locale().toString(now, Qt.locale().dateFormat(Locale.LongFormat))
    toolTipSubText: nextMeeting ? time(nextMeeting.start) + (cfg.nextMeeting === 0 ? "  " + nextMeeting.title : "") : ""
    toolTipTextFormat: Text.PlainText

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: root.t.openInApp
            icon.name: "office-calendar"
            onTriggered: root.sourceState === Source.State.Absent ? root.startApp() : root.showDay(root.todayKey)
        }
    ]

    onExpandedChanged: isExpanded => {
        selected = Month.fromKey(todayKey); // closed too: the clock looks at this month
        if (isExpanded && source) source.refresh();
    }
    onTodayKeyChanged: selected = Month.fromKey(todayKey)
    onDaysChanged: passing.restart()

    /** Months passed quickly are not asked for one by one. */
    Timer {
        id: passing
        interval: 250
        onTriggered: root.want()
    }

    /** Today and tomorrow are always wanted, for the next meeting, also while another month is looked at. */
    function want() {
        if (!source) return;
        const month = [days[0].key, Month.dayKey(Month.addDays(days[41].date, 1))];
        const near = [todayKey, Month.dayKey(Month.addDays(Month.fromKey(todayKey), 2))];
        const ranges = near[0] >= month[0] && near[1] <= month[1] ? [month] : [month, near];
        source.want(ranges);
    }

    Component.onCompleted: {
        source = new Source.Source(ask, () => {
            sourceState = source.state;
            events = source.events();
        });
        want();
        source.setPresent(watcher.registered);
    }

    // ---- the clock -----------------------------------------------------
    P5Support.DataSource {
        property string zone: ""
        engine: "time"
        connectedSources: ["Local"]
        interval: root.cfg.showSeconds ? 1000 : 60000
        intervalAlignment: root.cfg.showSeconds ? P5Support.Types.NoAlignment : P5Support.Types.AlignToMinute
        onNewData: (name, data) => {
            if (zone !== "" && zone !== data["Timezone"]) Date.timeZoneUpdated();
            zone = data["Timezone"];
            root.now = new Date();
        }
    }

    // ---- the app on the session bus --------------------------------------
    readonly property string path: "/io/github/ordaolmayanadam/Postaci/Calendar"
    readonly property string iface: "io.github.ordaolmayanadam.Postaci.Calendar1"

    /** For the source: the property or the list. */
    function ask(what, args, then) {
        if (what === "PanelAllowed") call("org.freedesktop.DBus.Properties", "Get", [iface, what], a => then(a.error ? a : { value: a.value === "true" }));
        else call(iface, what, args, then);
    }

    function call(iface, member, args, then) {
        const reply = DBus.SessionBus.asyncCall({
            service: cfg.busName, path: path, iface: iface, member: member, signature: "(" + "s".repeat(args.length) + ")", arguments: args,
        });
        reply.finished.connect(() => {
            const answer = reply.isError ? { error: reply.error.name || "unknown" } : { value: String(reply.value) }; // Plasma wraps the bus's types in its own
            reply.destroy();
            then(answer);
        });
    }

    DBus.DBusServiceWatcher {
        id: watcher
        busType: DBus.BusType.Session
        watchedService: root.cfg.busName
        onRegisteredChanged: if (root.source) root.source.setPresent(registered)
    }

    // Plasma 6.3 has no type for a signal: there the source asks by itself (`poll`).
    property QtObject changes: null
    Timer {
        id: poller
        interval: 60000
        repeat: true
        running: watcher.registered && root.changes === null
        onTriggered: root.source.poll()
    }
    Item {
        id: holder
        Component.onCompleted: {
            const type = Qt.createComponent("Changes.qml");
            if (type.status === Component.Ready) root.changes = type.createObject(holder, { service: root.cfg.busName, path: root.path, iface: root.iface });
        }
    }
    Connections {
        target: root.changes
        ignoreUnknownSignals: true
        function onChanged() { root.source.refresh(); }
    }

    // ---- opening the app -------------------------------------------------
    function showEvent(id) {
        call(iface, "ShowEvent", [id, ""], shown);
    }

    function showDay(key) {
        call(iface, "ShowDay", [key, ""], shown);
    }

    function shown(answer) {
        if (answer.error) {
            source.refresh(); // it says why
            return;
        }
        expanded = false;
        raiser.active = false;
        raiser.active = true;
    }

    /** The app cannot take the focus by itself on Wayland; the panel can give it. */
    Loader {
        id: raiser
        active: false
        source: "Raiser.qml"
        onLoaded: item.done.connect(() => Qt.callLater(() => { raiser.active = false; }))
    }

    function startApp() {
        launcher.connectSource("kstart --application io.github.ordaolmayanadam.Postaci");
    }
    P5Support.DataSource {
        id: launcher
        engine: "executable"
        onNewData: name => disconnectSource(name)
    }
}
