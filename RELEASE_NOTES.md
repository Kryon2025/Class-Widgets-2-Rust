# Class Widgets 2 · Rust 预览版 2.0.0.dev20261129

首个可运行的 Rust 重写预览版：界面直接复用原版 QML，Rust/C++ 负责后端。

## 已实现

- 桌面小组件条（原版 MainInterface.qml）：添加/删除/拖动排序、编辑模式、悬停隐藏
- 窗口裁剪 + 点击穿透：不遮挡桌面，除小组件区域外点击可穿透
- 托盘：左右键都打开原版快捷面板（无额外菜单）
- 设置窗口：原版 Windows/Settings.qml（首页 / 通用 / 小组件 / 互动 / 个性化 / 通知与时间 / 插件 / 关于 / 更新）
- 课表编辑器：原版 Windows/Editor.qml（首页 / 时间线 / 课程表 / 科目 / 设置）
- 中英文本地化（复用原版翻译），系统托盘，开机自启开关，通知提供者开关

## 未完成

- CSES / JSON 课表导入导出（占位）
- 通知声音播放与选择
- 插件广场 / 更新摘要 / 调试器窗口的网络部分
- overlay（相册）小组件后端

## 运行

Windows 10/11 x64，解压后双击 \`cw2-app.exe\`。

## 说明

界面与资源来自原版 Class Widgets 2（MIT License）：

- 原版 GitHub：https://github.com/RinLit-233-shiroko/Class-Widgets-2
- 原版 QQ 讨论群（Q群1）：1060640788（https://qm.qq.com/q/E7oAD4hNbW）
