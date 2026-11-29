import QtQuick
import QtQuick.Window as QQW
import QtQuick.Layouts
import RinUI

// Class Widgets 2 (Rust) 主界面：屏幕顶部居中的悬浮小组件条。
// 结构对应原版 MainInterface.qml + widgets/Time|currentActivity|eventCountdown 的简化整合。
QQW.Window {
    id: root
    visible: true
    flags: Qt.FramelessWindowHint | Qt.Window | Qt.WindowStaysOnTopHint | Qt.Tool
    color: "transparent"
    title: "Class Widgets 2"

    // ---------- 配置（来自 Backend.getPreferences()）----------
    property var prefs: ({})
    readonly property real scaleFactor: (prefs.scale_factor !== undefined ? prefs.scale_factor : 1.0)
    readonly property real offsetX: (prefs.widgets_offset_x !== undefined ? prefs.widgets_offset_x : 0)
    readonly property real offsetY: (prefs.widgets_offset_y !== undefined ? prefs.widgets_offset_y : 24)
    readonly property string anchor: (prefs.widgets_anchor !== undefined ? prefs.widgets_anchor : "top_center")
    readonly property real cardRadius: (prefs.widget_corner_radius !== undefined ? prefs.widget_corner_radius : 22)
    readonly property real barOpacity: (prefs.opacity !== undefined ? prefs.opacity : 1.0)
    readonly property bool miniMode: (prefs.mini_mode !== undefined ? prefs.mini_mode : false)

    // ---------- 运行时快照（来自 Backend.tick()）----------
    property var snap: ({ hasSchedule: false, status: "free", remaining: {minute: 0, second: 0},
                          progress: 0, nextEntries: [], dayEntries: [] })
    property var dateTime: ({ year: 1900, month: 1, day: 1, weekday: 1, hour: 0, minute: 0, second: 0 })
    property int prefsGeneration: 0

    // 状态色：与原版 currentActivity.qml 保持一致（科目色优先）
    readonly property color statusColor: {
        var c = snap.subject && snap.subject.color ? snap.subject.color : "";
        if (c) return c;
        switch (snap.status) {
            case "free":
            case "break": return "#46CEA3";
            case "class": return "#D28B59";
            case "preparation": return "#9151d8";
            default: return "#605ed2";
        }
    }

    // ---------- 尺寸与位置（锚定 + 偏移，对应原版 WidgetsContainer）----------
    width: Math.round(bar.implicitWidth * scaleFactor)
    height: Math.round(bar.implicitHeight * scaleFactor)
    x: {
        var w = width;
        if (anchor.indexOf("left") >= 0) return offsetX;
        if (anchor.indexOf("right") >= 0) return screen.width - w - offsetX;
        return Math.round((screen.width - w) / 2) + offsetX;
    }
    y: {
        if (anchor.indexOf("bottom") === 0) return screen.height - height - offsetY;
        return offsetY;
    }

    // 多显示器：优先使用配置指定的屏幕，否则第一块
    property var screen: {
        var want = prefs.display;
        var screens = Qt.application.screens;
        if (want) {
            for (var i = 0; i < screens.length; i++) {
                if (screens[i].name === want) return screens[i];
            }
        }
        return screens[0];
    }

    // ---------- 定时刷新 ----------
    Timer {
        id: tickTimer
        interval: 500
        repeat: true
        running: true
        onTriggered: {
            var raw = Backend.tick();
            if (raw && raw.length > 0) {
                var next = JSON.parse(raw);
                if (next.configGeneration !== undefined
                    && next.configGeneration !== root.prefsGeneration) {
                    root.prefsGeneration = next.configGeneration;
                    root.prefs = JSON.parse(Backend.getPreferences());
                }
                root.snap = next;
                // 托盘「显示 / 隐藏小组件」
                if (next.toggleVisible) root.visible = !root.visible;
            }
            root.dateTime = JSON.parse(Backend.getDateTime());
        }
    }

    Component.onCompleted: {
        root.prefs = JSON.parse(Backend.getPreferences());
        root.dateTime = JSON.parse(Backend.getDateTime());
        root.snap = JSON.parse(Backend.tick());
    }

    // ---------- 主体 ----------
    Rectangle {
        id: bar
        implicitWidth: row.implicitWidth + 32
        implicitHeight: row.implicitHeight + 16
        radius: root.cardRadius
        color: Theme.currentTheme.colors.cardColor
        opacity: root.barOpacity
        border.width: Theme.currentTheme.appearance.borderWidth
        border.color: Theme.currentTheme.colors.cardBorderColor

        // 悬浮隐藏（对应 interactions.hover_fade 的简化版）
        Behavior on opacity { NumberAnimation { duration: 200 } }

        RowLayout {
            id: row
            anchors.centerIn: parent
            spacing: 12

            // ===== 时间小组件 =====
            RowLayout {
                spacing: 2
                Text {
                    text: (root.dateTime.hour < 10 ? "0" : "") + root.dateTime.hour
                    font.pixelSize: 34
                    font.weight: Font.DemiBold
                    font.family: root.prefs.font !== undefined ? root.prefs.font : "Microsoft YaHei"
                    color: Theme.currentTheme.colors.textColor
                }
                Text {
                    text: ":"
                    font.pixelSize: 28
                    font.weight: Font.DemiBold
                    color: Theme.currentTheme.colors.textSecondaryColor
                    Layout.bottomMargin: 2
                }
                Text {
                    text: (root.dateTime.minute < 10 ? "0" : "") + root.dateTime.minute
                    font.pixelSize: 34
                    font.weight: Font.DemiBold
                    font.family: root.prefs.font !== undefined ? root.prefs.font : "Microsoft YaHei"
                    color: Theme.currentTheme.colors.textColor
                }
                Text {
                    text: ":"
                    font.pixelSize: 28
                    font.weight: Font.DemiBold
                    color: Theme.currentTheme.colors.textSecondaryColor
                    Layout.bottomMargin: 2
                    visible: root.prefs.countdown_precision !== "minute"
                }
                Text {
                    text: (root.dateTime.second < 10 ? "0" : "") + root.dateTime.second
                    font.pixelSize: 34
                    font.weight: Font.DemiBold
                    font.family: root.prefs.font !== undefined ? root.prefs.font : "Microsoft YaHei"
                    color: Theme.currentTheme.colors.textSecondaryColor
                    visible: root.prefs.countdown_precision !== "minute"
                }
                // 日期 / 星期
                ColumnLayout {
                    spacing: 0
                    Layout.leftMargin: 8
                    Layout.bottomMargin: 2
                    Text {
                        text: root.dateTime.month + "月" + root.dateTime.day + "日"
                        font.pixelSize: 12
                        color: Theme.currentTheme.colors.textSecondaryColor
                    }
                    Text {
                        text: ["周一","周二","周三","周四","周五","周六","周日"][root.dateTime.weekday - 1]
                        font.pixelSize: 12
                        color: Theme.currentTheme.colors.textTertialyColor
                    }
                }
            }

            // 分隔线
            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: 36
                Layout.topMargin: 4
                Layout.bottomMargin: 4
                color: Theme.currentTheme.colors.dividerBorderColor
            }

            // ===== 当前课程小组件 =====
            RowLayout {
                spacing: 8
                visible: !root.miniMode

                // 状态圆点（对应原版 backgroundArea 光影圆）
                Rectangle {
                    width: 26
                    height: 26
                    radius: 13
                    color: root.statusColor
                    opacity: 0.85
                }

                ColumnLayout {
                    spacing: 0
                    Text {
                        text: {
                            if (snap.subject && snap.subject.name) return snap.subject.name;
                            if (snap.title) return snap.title;
                            switch (snap.status) {
                                case "class": return "上课中";
                                case "activity": return "活动中";
                                case "break": return "课间休息";
                                case "preparation": return "即将开始";
                                default: return "现在没课";
                            }
                        }
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        font.family: root.prefs.font !== undefined ? root.prefs.font : "Microsoft YaHei"
                        color: Theme.currentTheme.colors.textColor
                    }
                    Text {
                        text: {
                            var sub = snap.subject;
                            if (sub && sub.teacher) return sub.teacher;
                            if (snap.entry) return snap.entry.startTime + " - " + snap.entry.endTime;
                            return "";
                        }
                        font.pixelSize: 11
                        color: Theme.currentTheme.colors.textTertialyColor
                        visible: text.length > 0
                    }
                }
            }

            // 分隔线
            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: 36
                Layout.topMargin: 4
                Layout.bottomMargin: 4
                color: Theme.currentTheme.colors.dividerBorderColor
                visible: !root.miniMode
            }

            // ===== 倒计时小组件 =====
            ColumnLayout {
                spacing: 2
                visible: !root.miniMode

                RowLayout {
                    spacing: 4
                    Text {
                        text: (snap.remaining.minute < 10 ? "0" : "") + snap.remaining.minute
                            + ":" + (snap.remaining.second < 10 ? "0" : "") + snap.remaining.second
                        font.pixelSize: 26
                        font.weight: Font.DemiBold
                        font.family: root.prefs.font !== undefined ? root.prefs.font : "Microsoft YaHei"
                        color: root.statusColor
                    }
                    Text {
                        text: snap.status === "preparation" ? "后上课"
                            : (snap.entry ? "后下课" : "后上课")
                        font.pixelSize: 11
                        color: Theme.currentTheme.colors.textTertialyColor
                        Layout.bottomMargin: 3
                    }
                }

                // 进度条（对应原版 progress）
                Rectangle {
                    Layout.preferredWidth: 96
                    Layout.preferredHeight: 4
                    radius: 2
                    color: Theme.currentTheme.colors.controlFillColor
                    Rectangle {
                        width: Math.round(parent.width * Math.min(1, Math.max(0, snap.progress)))
                        height: parent.height
                        radius: parent.radius
                        color: root.statusColor
                    }
                }
            }


            // ===== 下一节（悬浮提示行） =====
            ColumnLayout {
                spacing: 0
                visible: !root.miniMode && snap.nextEntries && snap.nextEntries.length > 0
                Text {
                    text: "下一节"
                    font.pixelSize: 10
                    color: Theme.currentTheme.colors.textTertialyColor
                }
                Text {
                    text: {
                        var list = snap.nextEntries || [];
                        if (list.length === 0) return "";
                        var n = list[0];
                        var name = n.subjectName || n.title || "";
                        return n.startTime + " " + name;
                    }
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Theme.currentTheme.colors.textSecondaryColor
                }
            }

            // 分隔线
            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: 36
                Layout.topMargin: 4
                Layout.bottomMargin: 4
                color: Theme.currentTheme.colors.dividerBorderColor
            }

            // ===== 设置入口 =====
            Rectangle {
                id: gearButton
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 6
                color: gearArea.containsMouse
                    ? Theme.currentTheme.colors.controlFillColor
                    : "transparent"

                Icon {
                    anchors.centerIn: parent
                    icon: "ic_fluent_settings_20_regular"
                    size: 16
                    color: Theme.currentTheme.colors.textSecondaryColor
                }

                MouseArea {
                    id: gearArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Backend.openSettings()
                }
            }
        }
    }
}
