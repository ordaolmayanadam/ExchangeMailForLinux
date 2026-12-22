// Brings the app's window to the front, as a click on it in the task manager does. From the tray the window takes a
// moment to come.
import QtQuick
import org.kde.taskmanager as TaskManager

Item {
    signal done()

    TaskManager.TasksModel {
        id: tasks
        groupMode: TaskManager.TasksModel.GroupDisabled
    }

    Timer {
        property int tries: 0
        interval: 100
        repeat: true
        running: true
        onTriggered: {
            for (let i = 0; i < tasks.count; i++) {
                const id = String(tasks.data(tasks.index(i, 0), TaskManager.AbstractTasksModel.AppId));
                if (id.replace(/\.desktop$/, "") !== "io.github.ordaolmayanadam.Postaci") continue;
                tasks.requestActivate(tasks.makeModelIndex(i));
                stop();
                parent.done();
                return;
            }
            if (++tries >= 30) {
                stop();
                parent.done();
            }
        }
    }
}
