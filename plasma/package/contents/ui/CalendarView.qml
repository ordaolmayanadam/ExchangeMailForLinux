// The window over the panel: the month at the left, the day's events at the right.
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: view

    readonly property alias holidays: holidayNames

    Layout.minimumWidth: Kirigami.Units.gridUnit * 32
    Layout.minimumHeight: Kirigami.Units.gridUnit * 19
    Layout.preferredWidth: Kirigami.Units.gridUnit * 38
    Layout.preferredHeight: Kirigami.Units.gridUnit * 22

    Holidays { id: holidayNames }

    RowLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        MonthGrid {
            holidays: holidayNames
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 1
            focus: true
        }
        Kirigami.Separator { Layout.fillHeight: true }
        Agenda {
            holidays: holidayNames
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 1
        }
    }
}
