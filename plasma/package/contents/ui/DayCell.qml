// A day of the month.
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import "../code/month.mjs" as Month

MouseArea {
    id: cell

    required property var day
    required property var events
    required property var holidays
    readonly property bool today: day.key === root.todayKey
    readonly property bool chosen: day.key === Month.dayKey(root.selected)

    hoverEnabled: true
    Accessible.role: Accessible.Button
    Accessible.name: [Qt.locale().toString(day.date, Qt.locale().dateFormat(Locale.LongFormat))]
        .concat(holidays, events.length ? [root.t.events.replace("%1", events.length)] : []).join(", ")
    Accessible.selected: chosen
    Accessible.onPressAction: clicked(null)

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Kirigami.Units.cornerRadius
        color: cell.today ? Kirigami.Theme.highlightColor : cell.chosen || cell.containsMouse ? Kirigami.Theme.highlightColor : Kirigami.Theme.textColor
        opacity: cell.today ? 1 : cell.chosen ? 0.35 : cell.containsMouse ? 0.15 : 0
    }
    // Today and looked at, both.
    Rectangle {
        anchors.fill: parent
        anchors.margins: 3
        visible: cell.today && cell.chosen
        radius: Kirigami.Units.cornerRadius
        color: Qt.alpha(Kirigami.Theme.highlightedTextColor, 0)
        border.color: Kirigami.Theme.highlightedTextColor
        opacity: 0.6
    }
    PlasmaComponents.Label {
        anchors.centerIn: parent
        text: cell.day.day
        textFormat: Text.PlainText
        color: cell.today ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
        opacity: cell.day.inMonth || cell.today ? 1 : 0.45
        font.bold: cell.today
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Math.round(parent.height * 0.1)
        spacing: 2
        opacity: cell.day.inMonth || cell.today ? 1 : 0.45
        // A holiday or a special day: a dot in the text's color.
        Rectangle {
            visible: cell.holidays.length > 0
            width: Math.max(4, Math.round(Kirigami.Units.smallSpacing))
            height: width
            radius: width / 2
            color: cell.today ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
            opacity: 0.5
        }
        Repeater {
            model: Math.min(3, cell.events.length)
            Rectangle {
                width: Math.max(4, Math.round(Kirigami.Units.smallSpacing))
                height: width
                radius: width / 2
                color: cell.today ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.highlightColor
            }
        }
    }
}
