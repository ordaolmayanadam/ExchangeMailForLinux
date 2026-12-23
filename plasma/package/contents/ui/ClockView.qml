// In the panel: the time, the date and, shortly before it, the next meeting.
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

MouseArea {
    id: view

    readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    readonly property bool below: vertical || root.cfg.datePosition === 1
    readonly property real thickness: vertical ? width : height
    /** Automatic: as large as the panel's thickness allows, one or two lines. */
    readonly property real size: root.cfg.autoFont
        ? Math.max(8, Math.min(vertical ? width * 0.3 : height * (below && root.cfg.showDate ? 0.36 : 0.5), Kirigami.Units.gridUnit * 2))
        : root.cfg.fontSize * Screen.pixelDensity * 25.4 / 72

    component Words: PlasmaComponents.Label {
        textFormat: Text.PlainText
        font.family: root.cfg.autoFont || root.cfg.fontFamily === "" ? Kirigami.Theme.defaultFont.family : root.cfg.fontFamily
        font.weight: root.cfg.autoFont ? Font.Normal : root.cfg.fontWeight
        font.pixelSize: Math.round(view.size)
        fontSizeMode: view.vertical ? Text.HorizontalFit : Text.FixedSize
        minimumPixelSize: 6
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        Layout.fillWidth: view.vertical
        Layout.alignment: Qt.AlignCenter
    }

    Layout.minimumWidth: vertical ? -1 : line.implicitWidth + Kirigami.Units.smallSpacing * 2
    Layout.preferredWidth: Layout.minimumWidth
    Layout.minimumHeight: vertical ? line.implicitHeight + Kirigami.Units.smallSpacing * 2 : -1
    Layout.preferredHeight: Layout.minimumHeight

    Accessible.role: Accessible.Button
    Accessible.name: root.timeText + ", " + root.dateText + (next.visible ? ", " + next.text : "")
    Accessible.onPressAction: root.expanded = !root.expanded
    onClicked: root.expanded = !root.expanded

    GridLayout {
        id: line
        anchors.centerIn: parent
        width: view.vertical ? view.width - Kirigami.Units.smallSpacing : implicitWidth
        flow: view.vertical ? GridLayout.TopToBottom : GridLayout.LeftToRight
        columnSpacing: Math.round(view.size * 0.8)
        rowSpacing: 0

        GridLayout {
            flow: view.below ? GridLayout.TopToBottom : GridLayout.LeftToRight
            columnSpacing: Math.round(view.size * 0.5)
            rowSpacing: 0
            Layout.fillWidth: view.vertical

            Words { text: root.timeText; font.features: ({ "tnum": 1 }) }
            Words {
                visible: root.cfg.showDate
                text: root.dateText
                font.pixelSize: Math.round(view.size * (view.below ? 0.85 : 1))
            }
        }

        Words {
            id: next
            visible: root.nextMeeting !== null
            text: root.nextMeeting === null ? "" : root.time(root.nextMeeting.start) + (root.cfg.nextMeeting === 0 && !view.vertical ? " " + root.nextMeeting.title : "")
            color: Kirigami.Theme.highlightColor
            elide: Text.ElideRight
            Layout.maximumWidth: view.vertical ? view.width : Math.round(view.size * 18)
        }
    }
}
