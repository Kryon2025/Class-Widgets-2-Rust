<div align="center">

<img src="crates/cw2-app/assets/images/logo.png" height="120" alt="Class Widgets 2 Rust">

<h1>Class Widgets 2 · Rust 重写版</h1>

<p>用 Rust + C++ / Qt Quick 重写的 Class Widgets 2，直接复用原版 QML 界面，目标是与原版 Python 实现功能一致。</p>

[![星标](https://img.shields.io/github/stars/Kryon2025/Class-Widgets-2-Rust?style=for-the-badge&color=orange&label=%E6%98%9F%E6%A0%87)](https://github.com/Kryon2025/Class-Widgets-2-Rust)
[![稳定版](https://img.shields.io/github/v/release/Kryon2025/Class-Widgets-2-Rust?label=%E7%A8%B3%E5%AE%9A%E7%89%88&color=purple&style=for-the-badge)](https://github.com/Kryon2025/Class-Widgets-2-Rust/releases)
[![预览版](https://img.shields.io/github/v/release/Kryon2025/Class-Widgets-2-Rust?include_prereleases&label=%E9%A2%84%E8%A7%88%E7%89%88&color=yellow&style=for-the-badge)](https://github.com/Kryon2025/Class-Widgets-2-Rust/releases)
[![开源许可](https://img.shields.io/github/license/Kryon2025/Class-Widgets-2-Rust?label=%E5%BC%80%E6%BA%90%E8%AE%B8%E5%8F%AF%E8%AF%81&style=for-the-badge)](https://github.com/Kryon2025/Class-Widgets-2-Rust/blob/main/LICENSE)
[![下载量](https://img.shields.io/github/downloads/Kryon2025/Class-Widgets-2-Rust/total.svg?label=%E4%B8%8B%E8%BD%BD%E9%87%8F&color=darkgreen&style=for-the-badge)](https://github.com/Kryon2025/Class-Widgets-2-Rust/releases)

</div>

> [!NOTE]
> 当前是**预览版（alpha）**，版本号 `2.0.0.dev20261129`。
> 界面 QML、RinUI、资源均取自原版 Class Widgets 2；Rust 侧负责配置、课表运行时、编辑器与窗口管理。

## 这是什么

Class Widgets 2 的 Rust 重写实验：`rinui-host` 负责 Qt Quick 引擎与 RinUI 模块，界面**原样复用原版 QML**（`crates/cw2-app/qml-cw`），后端用 `crates/cw2-core`（Rust）+ `native/cw2_qml_api.cpp`（C++ QObject）实现与原版 Python 端同名的上下文属性：

`Configs`、`AppCentral`、`WidgetsModel`、`CWThemeManager`、`PathManager`、`WindowManager`、`UtilsBackend`、`PluginManager`。

## 已完成

- 桌面小组件条（原版 `MainInterface.qml`），含编辑模式、拖动排序、添加/删除小组件、悬停隐藏；
- 窗口裁剪 + 点击穿透（原版 `WidgetsManager` 的 `setMask` 逻辑），不会遮挡桌面点击；
- 托盘：左右键均打开原版快捷面板，无额外菜单；
- 设置窗口：原版 `Windows/Settings.qml`（首页 / 通用 / 小组件 / 互动 / 个性化 / 通知与时间 / 插件 / 关于 / 更新）；
- 课表编辑器：原版 `Windows/Editor.qml` + Rust 版 `ScheduleEditor`（时间线 / 课程表 / 科目 / 覆盖项 / 按周次解析 / 文件管理）；
- 中英文本地化：复用原版 `assets/locales` 翻译；
- 系统托盘、开机自启、通知提供者开关。

## 未完成

- CSES / JSON 课表导入导出（`ScheduleIO` 仅留占位）；
- 通知声音播放与选择（需要接入 Qt Multimedia）；
- 插件广场 / 更新摘要 / 调试器窗口的网络与数据部分；
- overlay（相册）小组件的后端。

## 构建 / 运行

```bat
set QMAKE=C:\Qt\6.12.0\msvc2022_64\bin\qmake.exe
set PATH=C:\Qt\6.12.0\msvc2022_64\bin;%PATH%
tools\cargo-msvc.bat run
```

调试开关（不设则不生效）：`CW2_OPEN_WINDOW=settings|editor`、`CW2_GRAB_DIR=<目录>`、`CW2_TOPMOST=1`、`CW2_OPEN_PANEL_ON_START=1`。

## 致谢与来源

本项目是 [原版 Class Widgets 2](https://github.com/RinLit-233-shiroko/Class-Widgets-2) 的 Rust 重写，界面与资源来自原版，遵循同一 MIT 协议：

- 原版 GitHub：<https://github.com/RinLit-233-shiroko/Class-Widgets-2>
- 原版 QQ 讨论群（Q群1）：**1060640788**，加群链接 <https://qm.qq.com/q/E7oAD4hNbW>
- [RinUI](https://github.com/rinlit-233-shiroko/rin-ui) · [rinui-host](https://crates.io/crates/rinui-host) · Qt 6 / Qt Quick
