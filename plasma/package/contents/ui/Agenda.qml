// The events of the day looked at; a click opens one in the app.
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import "../code/events.mjs" as Events
import "../code/month.mjs" as Month
import "../code/source.mjs" as Source

ColumnLayout {
    id: view

    required property var holidays
    readonly property string key: Month.dayKey(root.selected)
    readonly property var events: root.eventsByDay[key] || []
    readonly property string why: ({
        [Source.State.Absent]: root.t.absent, [Source.State.Off]: root.t.off,
        [Source.State.SignedOut]: root.t.signedOut, [Source.State.Offline]: root.t.offline,
    })[root.sourceState] || ""

    /** The hours of an event on this day. */
    function hours(e) {
        if (e.allDay) return root.t.allDay;
        const part = Events.part(e, key);
        if (part.before && part.after) return root.t.continues;
        return (part.before ? "…" : root.time(e.start)) + " – " + (part.after ? "…" : root.time(e.end));
    }

    spacing: Kirigami.Units.smallSpacing

    RowLayout {
        // As high as the month's, with the button or without.
        Layout.minimumHeight: Kirigami.Units.gridUnit * 2
        Kirigami.Heading {
            level: 2
            textFormat: Text.PlainText
            text: Qt.locale().toString(root.selected, "d MMMM dddd")
            Layout.fillWidth: true
            elide: Text.ElideRight
        }
        PlasmaComponents.ToolButton {
            visible: root.sourceState === Source.State.Ready || root.sourceState === Source.State.Offline
            icon.name: "window-new"
            text: root.t.openDay
            display: PlasmaComponents.ToolButton.IconOnly
            onClicked: root.showDay(view.key)
            PlasmaComponents.ToolTip { text: parent.text }
        }
    }

    // Holidays and special days: a note to the date, with the month's dot. Small and over a line, as they are not of the
    // list under them, where a click opens something.
    Repeater {
        id: specialDays
        model: view.holidays.of(root.selected)
        RowLayout {
            id: note
            required property string modelData
            spacing: Kirigami.Units.smallSpacing * 2
            Rectangle {
                implicitWidth: Math.max(4, Math.round(Kirigami.Units.smallSpacing))
                implicitHeight: implicitWidth
                radius: width / 2
                color: Kirigami.Theme.textColor
                opacity: 0.5
            }
            PlasmaComponents.Label {
                text: note.modelData
                textFormat: Text.PlainText
                font: Kirigami.Theme.smallFont
                opacity: 0.75
                Layout.fillWidth: true
                wrapMode: Text.Wrap
            }
        }
    }
    Kirigami.Separator {
        objectName: "specialDaysEnd"
        visible: specialDays.count > 0
        Layout.fillWidth: true
        Layout.topMargin: Kirigami.Units.smallSpacing
        Layout.bottomMargin: Kirigami.Units.smallSpacing
    }

    PlasmaComponents.ScrollView {
        Layout.fillWidth: true
        Layout.fillHeight: true

        ListView {
            id: list
            model: view.events
            clip: true
            spacing: Kirigami.Units.smallSpacing
            activeFocusOnTab: count > 0
            Keys.onReturnPressed: if (currentIndex >= 0) root.showEvent(view.events[currentIndex].id)

            delegate: PlasmaComponents.ItemDelegate {
                id: row
                required property var modelData
                required property int index
                width: ListView.view.width
                highlighted: ListView.view.activeFocus && ListView.isCurrentItem
                Accessible.name: view.hours(modelData) + ", " + modelData.title + (modelData.location ? ", " + modelData.location : "")
                Accessible.description: root.t.openInApp
                onClicked: root.showEvent(modelData.id)

                contentItem: RowLayout {
                    spacing: Kirigami.Units.largeSpacing
                    // Filled when it takes the time, an outline when it is not sure or free.
                    Rectangle {
                        readonly property bool sure: !row.modelData.tentative && row.modelData.status !== "tentative" && row.modelData.status !== "free"
                        implicitWidth: Kirigami.Units.smallSpacing
                        Layout.fillHeight: true
                        radius: width / 2
                        color: sure ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.highlightColor, 0)
                        border.color: Kirigami.Theme.highlightColor
                    }
                    ColumnLayout {
                        spacing: 0
                        PlasmaComponents.Label {
                            text: row.modelData.title
                            textFormat: Text.PlainText
                            maximumLineCount: 2
                            wrapMode: Text.Wrap
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        PlasmaComponents.Label {
                            text: view.hours(row.modelData) + (row.modelData.location ? "  ·  " + row.modelData.location : "")
                            textFormat: Text.PlainText
                            font: Kirigami.Theme.smallFont
                            opacity: 0.75
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                }
            }

            PlasmaExtras.PlaceholderMessage {
                anchors.centerIn: parent
                width: parent.width - Kirigami.Units.gridUnit * 2
                visible: list.count === 0 && view.why === ""
                text: root.sourceState === Source.State.Ready ? root.t.nothing : root.t.loading
            }
        }
    }

    // Why there are no events, or why they may be old.
    RowLayout {
        visible: view.why !== ""
        Kirigami.Icon {
            source: "dialog-information"
            implicitWidth: Kirigami.Units.iconSizes.small
            implicitHeight: implicitWidth
        }
        PlasmaComponents.Label {
            text: view.why
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        PlasmaComponents.Button {
            visible: root.sourceState === Source.State.Absent
            text: root.t.start
            onClicked: root.startApp()
        }
    }
}
