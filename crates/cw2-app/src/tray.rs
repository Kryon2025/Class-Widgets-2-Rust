//! 系统托盘：图标 + 右键菜单（打开设置 / 显示隐藏小组件 / 退出）。
//!
//! 事件通过全局 channel 接收，在 backend.tick()（QML 每 500ms 调用）中轮询，
//! 保证 Qt 调用都发生在主线程。

use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// 托盘动作（由轮询产生，交给主线程执行）。
///
/// 原版行为：托盘左键/右键都是「打开快捷面板」，没有额外的右键菜单。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// 打开原版快捷面板（快捷面板本身由 QML 定位到光标处）
    OpenPanel,
}

/// 托盘句柄；必须在整个应用生命周期内持有，否则图标消失。
pub struct TrayHandle {
    _tray: TrayIcon,
}

/// 创建托盘图标（不挂右键菜单：与原版一致，左右键都打开快捷面板）。
pub fn create() -> Result<TrayHandle, Box<dyn std::error::Error>> {
    let img = image::load_from_memory(include_bytes!("../assets/tray_icon.png"))?.into_rgba8();
    let (w, h) = (img.width(), img.height());
    let icon = Icon::from_rgba(img.into_raw(), w, h)?;

    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Class Widgets 2")
        .build()?;
    Ok(TrayHandle { _tray: tray })
}

/// 非阻塞轮询托盘与菜单事件，返回待执行动作。
pub fn poll_actions() -> Vec<TrayAction> {
    let mut actions = Vec::new();

    while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
        log::debug!("tray event: {ev:?}");
        if let TrayIconEvent::Click {
            button: MouseButton::Left | MouseButton::Right,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            actions.push(TrayAction::OpenPanel);
        }
    }

    actions
}