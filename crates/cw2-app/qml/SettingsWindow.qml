import QtQuick
import QtQuick.Layouts
import RinUI

// 设置窗口：读写 configs.json 偏好设置（经 Backend.setPreference 落盘）。
// 注意：SettingItem 依赖显式宽度（Column + width），不用 ColumnLayout，
// 否则其内部 RowLayout（maximumWidth: parent.width*0.6）会递归重排导致标题丢失。
Window {
    id: settingsWindow
    visible: true
    width: 560
    height: 640
    minimumWidth: 480
    minimumHeight: 400
    title: "设置"
    // 二级窗口的系统 backdrop 未生效，显式给背景色（覆盖基类 transparent）
    color: Theme.currentTheme.colors.backgroundColor

    // 当前整份配置
    property var cfg: ({})
    // 首次 sync 完成前禁止写入（防控件初始化时 onValueChanged 抢跑）
    property bool ready: false

    // 锚定位置取值与标签（与原版 LayoutAnchor 枚举一致）
    readonly property var anchorValues: ["top_left", "top_center", "top_right",
                                        "bottom_left", "bottom_center", "bottom_right"]
    readonly property var anchorLabels: ["左上", "上中", "右上", "左下", "下中", "右下"]
    readonly property var precisionValues: ["second", "minute"]
    readonly property var precisionLabels: ["秒", "分钟"]

    function sync() {
        cfg = JSON.parse(Backend.getConfig())
        // 控件值直接赋值（不绑定），避免用户拖动打断绑定后无法回同步
        scaleSlider.value = num(cfg.preferences.scale_factor, 1.0)
        opacitySlider.value = num(cfg.preferences.opacity, 1.0)
        radiusSlider.value = num(cfg.preferences.widget_corner_radius, 22)
        anchorCombo.currentIndex = Math.max(0, anchorValues.indexOf(cfg.preferences.widgets_anchor))
        precisionCombo.currentIndex = Math.max(0, precisionValues.indexOf(cfg.preferences.countdown_precision))
        prepSpin.value = num(cfg.schedule.preparation_time, 2)
        offsetSpin.value = num(cfg.schedule.time_offset, 0)
        miniSwitch.checked = cfg.preferences.mini_mode === true
        lightSwitch.checked = cfg.preferences.lighting_effect === true
        hoverSwitch.checked = cfg.interactions.hover_fade === true
    }

    function num(v, fallback) {
        var n = Number(v)
        return isNaN(n) ? fallback : n
    }

    // 按点号路径从 cfg 取当前值（防写回循环用）
    function getPath(path) {
        var parts = path.split(".");
        var v = cfg;
        for (var i = 0; i < parts.length; i++) {
            if (v === undefined || v === null) return undefined;
            v = v[parts[i]];
        }
        return v;
    }

    // 写入一个配置项；ready 前禁写，与当前值相同则跳过（防初始化抢跑与回写循环）
    function set(path, value) {
        if (!ready) return;
        var cur = getPath(path);
        if (cur === value) return;
        if (Backend.setPreference(path, JSON.stringify(value))) {
            sync()
        }
    }

    Component.onCompleted: {
        sync()
        ready = true
    }


    Flickable {
        anchors.fill: parent
        contentHeight: col.height + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        // 用 Column（非 ColumnLayout）+ 显式宽度，规避 SettingItem 内部布局递归
        Column {
            id: col
            x: 16
            y: 16
            width: settingsWindow.width - 32
            spacing: 8
            // SettingItem 读取 parent 的这两个属性（RinUI 分组圆角约定）
            property bool roundContentEdgeItems: false
            property bool directionUp: true

            Text {
                width: parent.width
                typography: Typography.Title
                text: "外观"
            }

            SettingItem {
                width: parent.width
                title: "界面缩放"
                description: "小组件整体缩放比例"
                Slider {
                    id: scaleSlider
                    from: 0.5; to: 2.0; stepSize: 0.05
                    width: 160
                    onValueChanged: settingsWindow.set("preferences.scale_factor", value)
                }
            }

            SettingItem {
                width: parent.width
                title: "不透明度"
                description: "小组件背景不透明度"
                Slider {
                    id: opacitySlider
                    from: 0.2; to: 1.0; stepSize: 0.05
                    width: 160
                    onValueChanged: settingsWindow.set("preferences.opacity", value)
                }
            }

            SettingItem {
                width: parent.width
                title: "圆角半径"
                description: "小组件卡片圆角"
                Slider {
                    id: radiusSlider
                    from: 0; to: 60; stepSize: 1
                    width: 160
                    onValueChanged: settingsWindow.set("preferences.widget_corner_radius", value)
                }
            }

            SettingItem {
                width: parent.width
                title: "锚定位置"
                description: "小组件在屏幕上的停靠位置"
                ComboBox {
                    id: anchorCombo
                    model: settingsWindow.anchorLabels
                    width: 140
                    onActivated: (index) => settingsWindow.set("preferences.widgets_anchor", settingsWindow.anchorValues[index])
                }
            }

            SettingItem {
                width: parent.width
                title: "倒计时精度"
                description: "剩余时间的显示精度"
                ComboBox {
                    id: precisionCombo
                    model: settingsWindow.precisionLabels
                    width: 100
                    onActivated: (index) => settingsWindow.set("preferences.countdown_precision", settingsWindow.precisionValues[index])
                }
            }

            SettingItem {
                width: parent.width
                title: "迷你模式"
                description: "收起部分组件，仅保留时间与当前课程"
                Switch {
                    id: miniSwitch
                    onToggled: settingsWindow.set("preferences.mini_mode", checked)
                }
            }

            SettingItem {
                width: parent.width
                title: "光影效果"
                description: "显示状态色光影圆点"
                Switch {
                    id: lightSwitch
                    onToggled: settingsWindow.set("preferences.lighting_effect", checked)
                }
            }

            SettingItem {
                width: parent.width
                title: "悬停淡出"
                description: "鼠标悬停时小组件变淡"
                Switch {
                    id: hoverSwitch
                    onToggled: settingsWindow.set("interactions.hover_fade", checked)
                }
            }

            Item { width: parent.width; height: 12 }

            Text {
                width: parent.width
                typography: Typography.Title
                text: "课表"
            }

            SettingItem {
                width: parent.width
                title: "课前预备时长"
                description: "下一节课开始前进入预备状态的分钟数"
                SpinBox {
                    id: prepSpin
                    from: 0; to: 10
                    width: 120
                    onValueChanged: settingsWindow.set("schedule.preparation_time", value)
                }
            }

            SettingItem {
                width: parent.width
                title: "时间偏移"
                description: "内部计算时间偏移（秒），调试用"
                SpinBox {
                    id: offsetSpin
                    from: -600; to: 600; stepSize: 30
                    editable: true
                    width: 140
                    onValueChanged: settingsWindow.set("schedule.time_offset", value)
                }
            }

            Item { width: parent.width; height: 8 }

            Text {
                width: parent.width
                typography: Typography.Caption
                opacity: 0.7
                wrapMode: Text.WordWrap
                text: "改动会立即保存到 configs.json 并对主界面生效。"
            }
        }
    }
}
