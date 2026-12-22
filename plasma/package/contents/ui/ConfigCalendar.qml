import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami
import "../code/strings.mjs" as Strings

KCM.SimpleKCM {
    readonly property var t: Strings.strings(Qt.locale().standaloneMonthName(0))
    property int cfg_firstDayOfWeek
    property alias cfg_weekNumbers: weeks.checked
    property alias cfg_holidays: holidays.checked
    property alias cfg_nextMeeting: next.currentIndex
    property alias cfg_nextMinutes: minutes.value

    Kirigami.FormLayout {
        QQC2.ComboBox {
            Kirigami.FormData.label: t.firstDay
            // The system's, then Monday to Sunday.
            readonly property var days: [-1, 1, 2, 3, 4, 5, 6, 0]
            model: days.map(d => d < 0 ? t.systemDay : Qt.locale().standaloneDayName(d, Locale.LongFormat))
            currentIndex: Math.max(0, days.indexOf(cfg_firstDayOfWeek))
            onActivated: cfg_firstDayOfWeek = days[currentIndex]
        }
        QQC2.CheckBox { id: weeks; text: t.weekNumbers }
        QQC2.CheckBox { id: holidays; text: t.holidays }
        QQC2.Label { text: t.holidaysHint; font: Kirigami.Theme.smallFont; opacity: 0.75; wrapMode: Text.Wrap; Layout.maximumWidth: Kirigami.Units.gridUnit * 20 }

        Item { Kirigami.FormData.isSection: true }
        QQC2.ComboBox { id: next; Kirigami.FormData.label: t.next; model: t.nextModes }
        QQC2.Label { visible: next.currentIndex === 0; text: t.nextHint; font: Kirigami.Theme.smallFont; opacity: 0.75; wrapMode: Text.Wrap; Layout.maximumWidth: Kirigami.Units.gridUnit * 20 }
        QQC2.SpinBox {
            id: minutes
            Kirigami.FormData.label: t.nextMinutes
            enabled: next.currentIndex !== 2
            from: 5
            to: 240
            stepSize: 5
            textFromValue: value => t.minutes.replace("%1", value)
            valueFromText: text => parseInt(text) || 30
        }
    }
}
