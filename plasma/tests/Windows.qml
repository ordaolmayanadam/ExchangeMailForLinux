// The open windows, for the test against the app itself.
import org.kde.taskmanager as TaskManager

TaskManager.TasksModel {
    readonly property int appId: TaskManager.AbstractTasksModel.AppId
    readonly property int isActive: TaskManager.AbstractTasksModel.IsActive
    groupMode: TaskManager.TasksModel.GroupDisabled
}
