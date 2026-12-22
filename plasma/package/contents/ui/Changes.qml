// The app's word that the events changed. In a file of its own: Plasma 6.3 has no SignalWatcher.
import QtQuick
import org.kde.plasma.workspace.dbus as DBus

DBus.SignalWatcher {
    signal changed()

    busType: DBus.BusType.Session

    function dbusChanged() { changed(); }
}
