import QtQuick
import org.kde.plasma.configuration
import "../code/strings.mjs" as Strings

ConfigModel {
    readonly property var t: Strings.strings(Qt.locale().standaloneMonthName(0))

    ConfigCategory { name: t.appearance; icon: "preferences-desktop-color"; source: "ConfigAppearance.qml" }
    ConfigCategory { name: t.calendar; icon: "office-calendar"; source: "ConfigCalendar.qml" }
}
