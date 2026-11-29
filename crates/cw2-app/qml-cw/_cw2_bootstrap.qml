import QtQuick
import QtQuick.Window
import RinUI

// 启动引导：rinui-host 目前不会给二级窗口应用 Mica 背景，
// 而 RinUI 在 backdropEnabled=true 时会把窗口背景设为透明。
// 这里在启动时关闭 backdrop，让窗口使用主题的实色背景（与原版无 Mica 时一致）。
Window {
    id: bootstrap
    visible: false
    width: 0
    height: 0

    Component.onCompleted: {
        if (Utils.backdropEnabled) {
            Utils.backdropEnabled = false
            console.log("[CW2] backdrop disabled: no native mica on this host")
        }
    }
}
