// The holidays of Plasma's own plugin, for the regions chosen in its digital clock. It gives world days and the like in
// the same way as days off, so none is shown as one.
import QtQuick
import org.kde.plasma.workspace.calendar as PlasmaCalendar

Item {
    id: view

    /** Goes up when they were read, for what is bound to them. */
    property int read: 0

    /** The names of the date's holidays. */
    function of(date) {
        read;
        if (!root.cfg.holidays) return [];
        // More than one region can name the same day.
        const titles = [];
        for (const e of calendar.daysModel.eventsForDate(date))
            if (!titles.includes(e.title)) titles.push(e.title);
        return titles;
    }

    PlasmaCalendar.EventPluginsManager {
        id: plugins
        enabledPlugins: root.cfg.holidays ? ["holidaysevents"] : []
    }
    PlasmaCalendar.Calendar {
        id: calendar
        days: 7
        weeks: 6
        firstDayOfWeek: root.firstDay
        today: root.now
        displayedDate: root.selected
        Component.onCompleted: daysModel.setPluginsManager(plugins)
    }
    // Its answer comes after the days change.
    Connections {
        target: calendar.daysModel
        function onAgendaUpdated() { view.read++; }
    }
    Connections {
        target: plugins
        function onDataReady() { Qt.callLater(() => view.read++); }
    }
}
