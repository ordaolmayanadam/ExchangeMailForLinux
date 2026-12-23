// A month: its six weeks, today, the day looked at, and dots for the events.
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import "../code/month.mjs" as Month

FocusScope {
    id: view

    required property var holidays

    function go(date) { root.selected = date; }

    Keys.onPressed: event => {
        const day = root.selected;
        if (event.key === Qt.Key_Left) go(Month.addDays(day, LayoutMirroring.enabled ? 1 : -1));
        else if (event.key === Qt.Key_Right) go(Month.addDays(day, LayoutMirroring.enabled ? -1 : 1));
        else if (event.key === Qt.Key_Up) go(Month.addDays(day, -7));
        else if (event.key === Qt.Key_Down) go(Month.addDays(day, 7));
        else if (event.key === Qt.Key_PageUp) go(Month.addMonths(day, event.modifiers & Qt.ShiftModifier ? -12 : -1));
        else if (event.key === Qt.Key_PageDown) go(Month.addMonths(day, event.modifiers & Qt.ShiftModifier ? 12 : 1));
        else if (event.key === Qt.Key_Home) go(Month.fromKey(root.todayKey));
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.showDay(Month.dayKey(day));
        else return;
        event.accepted = true;
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Kirigami.Units.smallSpacing

        RowLayout {
            Layout.minimumHeight: Kirigami.Units.gridUnit * 2
            Kirigami.Heading {
                level: 2
                textFormat: Text.PlainText
                text: Qt.locale().standaloneMonthName(root.selected.getMonth()) + " " + root.selected.getFullYear()
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            PlasmaComponents.ToolButton {
                icon.name: "go-previous"
                text: root.t.previousMonth
                display: PlasmaComponents.ToolButton.IconOnly
                onClicked: view.go(Month.addMonths(root.selected, -1))
                PlasmaComponents.ToolTip { text: parent.text }
            }
            PlasmaComponents.ToolButton {
                text: root.t.today
                onClicked: view.go(Month.fromKey(root.todayKey))
            }
            PlasmaComponents.ToolButton {
                icon.name: "go-next"
                text: root.t.nextMonth
                display: PlasmaComponents.ToolButton.IconOnly
                onClicked: view.go(Month.addMonths(root.selected, 1))
                PlasmaComponents.ToolTip { text: parent.text }
            }
        }

        RowLayout {
            spacing: 0
            Item { visible: root.cfg.weekNumbers; Layout.fillWidth: false; Layout.preferredWidth: Kirigami.Units.gridUnit * 1.5 }
            Repeater {
                model: 7
                PlasmaComponents.Label {
                    required property int index
                    text: Qt.locale().standaloneDayName((root.firstDay + index) % 7, Locale.ShortFormat)
                    textFormat: Text.PlainText
                    font: Kirigami.Theme.smallFont
                    opacity: 0.7
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                }
            }
        }

        RowLayout {
            spacing: 0
            Layout.fillWidth: true
            Layout.fillHeight: true

            ColumnLayout {
                visible: root.cfg.weekNumbers
                spacing: 0
                Layout.fillWidth: false
                Layout.fillHeight: true
                Layout.preferredWidth: Kirigami.Units.gridUnit * 1.5
                Repeater {
                    model: 6
                    PlasmaComponents.Label {
                        required property int index
                        text: Month.isoWeek(Month.addDays(root.days[index * 7].date, (4 - root.firstDay + 7) % 7))
                        textFormat: Text.PlainText
                        font: Kirigami.Theme.smallFont
                        opacity: 0.5
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        Accessible.name: root.t.week + " " + text
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredHeight: 1
                    }
                }
            }

            GridLayout {
                columns: 7
                rowSpacing: 0
                columnSpacing: 0
                Layout.fillWidth: true
                Layout.fillHeight: true

                Repeater {
                    model: 42
                    DayCell {
                        required property int index
                        day: root.days[index]
                        events: root.eventsByDay[root.days[index].key] || []
                        holidays: view.holidays.of(root.days[index].date)
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredWidth: 1
                        Layout.preferredHeight: 1
                        onClicked: {
                            view.forceActiveFocus();
                            view.go(day.date);
                        }
                        // The first click may have turned the month: this cell then stands for another day.
                        onDoubleClicked: root.showDay(Month.dayKey(root.selected))
                    }
                }
            }
        }
    }
}
