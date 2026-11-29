//! 配置存储：读写 configs.json，保留未知字段。
//!
//! 原版 pydantic 配置允许 extra 字段（如 preferences.widgets_hide_depth），
//! 因此写回时基于原始 serde_json::Value 修改，而不是序列化 RootConfig。

use crate::config::RootConfig;
use std::path::{Path, PathBuf};

/// configs.json 的读写句柄。
pub struct ConfigStore {
    path: PathBuf,
    /// 文件原始内容（保未知字段）
    raw: serde_json::Value,
    /// 解析后的强类型配置（运行时使用）
    pub config: RootConfig,
}

impl ConfigStore {
    /// 加载配置文件；文件不存在时使用默认值（尚未落盘）。
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let raw = match std::fs::read_to_string(&path) {
            Ok(text) if !text.trim().is_empty() => serde_json::from_str(&text).unwrap_or_default(),
            _ => serde_json::to_value(RootConfig::default()).unwrap_or(serde_json::Value::Null),
        };
        let config = serde_json::from_value(raw.clone()).unwrap_or_default();
        Self { path, raw, config }
    }

    /// 按点号路径写入值（如 `preferences.mini_mode`），同步强类型配置，返回是否成功。
    ///
    /// 校验顺序：先在副本上设值并解析 RootConfig，成功才提交，
    /// 保证内存配置与文件内容始终一致。
    pub fn set(&mut self, dotted_path: &str, value: serde_json::Value) -> Result<(), String> {
        let mut new_raw = self.raw.clone();
        set_by_path(&mut new_raw, dotted_path, value)
            .ok_or_else(|| format!("路径无效: {dotted_path}"))?;
        let new_config: RootConfig = serde_json::from_value(new_raw.clone())
            .map_err(|e| format!("写入后配置解析失败: {e}"))?;
        self.raw = new_raw;
        self.config = new_config;
        Ok(())
    }

    /// 按点号路径读取值。
    pub fn get(&self, dotted_path: &str) -> Option<&serde_json::Value> {
        get_by_path(&self.raw, dotted_path)
    }

    /// 落盘（4 空格缩进、UTF-8 不转义，与原版 json.dump 一致）。
    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut buf = Vec::new();
        {
            let mut ser = serde_json::Serializer::with_formatter(
                &mut buf,
                serde_json::ser::PrettyFormatter::with_indent(b"    "),
            );
            serde::Serialize::serialize(&self.raw, &mut ser)
                .map_err(|e| format!("序列化失败: {e}"))?;
        }
        std::fs::write(&self.path, buf).map_err(|e| format!("写入失败: {e}"))
    }

    /// 原始 JSON（只读）。
    pub fn raw(&self) -> &serde_json::Value {
        &self.raw
    }

    /// 配置文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// 按点号路径在 JSON 对象上设值；中间层不存在或非对象时返回 None。
fn set_by_path(root: &mut serde_json::Value, dotted_path: &str, value: serde_json::Value) -> Option<()> {
    if dotted_path.is_empty() {
        return None;
    }
    let mut cur = root;
    let parts: Vec<&str> = dotted_path.split('.').collect();
    for (i, part) in parts.iter().enumerate() {
        if cur.as_object().is_none() {
            return None;
        }
        let last = i == parts.len() - 1;
        if last {
            cur.as_object_mut()?.insert((*part).to_string(), value);
            return Some(());
        }
        cur = cur.as_object_mut()?.entry((*part).to_string()).or_insert(
            serde_json::Value::Object(serde_json::Map::new()),
        );
    }
    None
}

/// 按点号路径读取。
fn get_by_path<'a>(root: &'a serde_json::Value, dotted_path: &str) -> Option<&'a serde_json::Value> {
    let mut cur = root;
    for part in dotted_path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cw2_cfgstore_{name}_{}.json", std::process::id()))
    }

    #[test]
    fn set_creates_missing_intermediate_and_preserves_unknown_fields() {
        let path = tmp_path("unknown");
        let _ = std::fs::remove_file(&path);
        // 模拟原版带 extra 字段的配置
        std::fs::write(
            &path,
            r#"{"app":{"version":"1.0","custom_extra":42},"preferences":{"widgets_hide_depth":3,"mini_mode":false}}"#,
        )
        .unwrap();
        let mut store = ConfigStore::load(&path);
        assert_eq!(store.config.app.version, "1.0");

        store
            .set("preferences.mini_mode", serde_json::json!(true))
            .unwrap();
        store
            .set("preferences.scale_factor", serde_json::json!(1.5))
            .unwrap();
        store.save().unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        // 未知字段保留
        assert_eq!(v["app"]["custom_extra"], 42);
        assert_eq!(v["preferences"]["widgets_hide_depth"], 3);
        // 已知字段更新
        assert_eq!(v["preferences"]["mini_mode"], true);
        assert_eq!(v["preferences"]["scale_factor"], 1.5);
        // 强类型同步
        assert!(store.config.preferences.mini_mode);
        assert!((store.config.preferences.scale_factor - 1.5).abs() < f64::EPSILON);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn set_rejects_invalid_path_without_committing() {
        let path = tmp_path("badpath");
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, r#"{"app":{"version":"1.0"}}"#).unwrap();
        let mut store = ConfigStore::load(&path);
        // 中间层是标量而非对象 → 拒绝
        let err = store.set("app.version.nested", serde_json::json!(1));
        assert!(err.is_err());
        // 状态未变
        assert_eq!(store.config.app.version, "1.0");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_roundtrips_with_four_space_indent() {
        let path = tmp_path("indent");
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, r#"{"app":{"debug_mode":false}}"#).unwrap();
        let mut store = ConfigStore::load(&path);
        store
            .set("app.debug_mode", serde_json::json!(true))
            .unwrap();
        store.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\n    \"app\""), "应为 4 空格缩进: {text}");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["app"]["debug_mode"], true);
        let _ = std::fs::remove_file(&path);
    }
}

