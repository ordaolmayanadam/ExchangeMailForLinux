import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami
import "../code/strings.mjs" as Strings

KCM.SimpleKCM {
    readonly property var t: Strings.strings(Qt.locale().standaloneMonthName(0))
    property alias cfg_hours: hours.currentIndex
    property alias cfg_showSeconds: seconds.checked
    property alias cfg_showDate: date.checked
    property alias cfg_datePosition: position.currentIndex
    property alias cfg_dateFormat: format.currentIndex
    property alias cfg_customDate: custom.text
    property alias cfg_autoFont: auto.checked
    property string cfg_fontFamily
    property alias cfg_fontSize: size.value
    property int cfg_fontWeight

    Kirigami.FormLayout {
        QQC2.ComboBox { id: hours; Kirigami.FormData.label: t.time; model: t.hours }
        QQC2.CheckBox { id: seconds; text: t.seconds }

        Item { Kirigami.FormData.isSection: true }
        QQC2.CheckBox { id: date; Kirigami.FormData.label: t.date; text: t.showDate }
        QQC2.ComboBox { id: position; enabled: date.checked; model: t.datePosition }
        QQC2.ComboBox { id: format; enabled: date.checked; Kirigami.FormData.label: t.dateFormat; model: t.dateFormats }
        QQC2.TextField { id: custom; visible: format.currentIndex === 3; enabled: date.checked; placeholderText: t.customHint }

        Item { Kirigami.FormData.isSection: true }
        QQC2.CheckBox { id: auto; Kirigami.FormData.label: t.font; text: t.autoFont }
        QQC2.ComboBox {
            enabled: !auto.checked
            model: Qt.fontFamilies()
            currentIndex: model.indexOf(cfg_fontFamily || Kirigami.Theme.defaultFont.family)
            onActivated: cfg_fontFamily = currentText
        }
        QQC2.SpinBox { id: size; Kirigami.FormData.label: t.size; enabled: !auto.checked; from: 6; to: 72 }
        QQC2.ComboBox {
            readonly property var weights: [400, 500, 600, 700]
            Kirigami.FormData.label: t.bold
            enabled: !auto.checked
            model: t.weights
            currentIndex: Math.max(0, weights.indexOf(cfg_fontWeight))
            onActivated: cfg_fontWeight = weights[currentIndex]
        }
    }
}
