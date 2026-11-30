//! プラグイン設定（要件書 §4.5）。
//!
//! **重要（S8）**: `config2.h` は汎用の設定保存機構ではない。提供されるのは
//! `app_data_path` と言語/スタイルの読み取りのみ。よって設定は
//! `CONFIG_HANDLE.app_data_path` 配下の自前ファイル（config.json）に永続化する。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteBase {
    /// カーソル（右クリック）位置基準。右クリックメニューからの既定。
    Cursor,
    /// 現在フレーム＋現在選択レイヤー。ショートカットからの既定。
    CurrentFrame,
    /// 元位置基準（コピー元と同じ絶対位置）。
    OriginalPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionStrategy {
    /// 衝突したオブジェクトのみスキップ（既定）。
    Skip,
    /// 空きが見つかるまでレイヤーを下方向に探索。
    ShiftDown,
    /// 1 つでも衝突したら全体を中止しロールバック。
    Abort,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub paste_base: PasteBase,
    pub collision: CollisionStrategy,
    /// クリップボードに CF_UNICODETEXT も併記するか。
    pub also_write_text: bool,
    /// 貼り付け後に生成物を選択状態にするか。
    pub select_after_paste: bool,
    /// ステータス通知を出すか。
    pub status_notify: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // フェーズ1 の既定値（要件書 §4.5）。
        Settings {
            paste_base: PasteBase::Cursor,
            collision: CollisionStrategy::Skip,
            also_write_text: true,
            select_after_paste: true,
            status_notify: true,
        }
    }
}

impl Settings {
    /// `app_data_path`（config2.h の CONFIG_HANDLE.app_data_path）を受け取り、
    /// `<app_data_path>/object_clipboard/config.json` を組み立てる。
    pub fn config_path(app_data_path: &std::path::Path) -> std::path::PathBuf {
        app_data_path.join("object_clipboard").join("config.json")
    }

    /// 読み込み。無ければ既定値。壊れていても既定値にフォールバック（設定は破壊しない）。
    pub fn load(path: &std::path::Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    /// 保存。親ディレクトリを作成してから書き込む。
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let s = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_phase1() {
        let d = Settings::default();
        assert_eq!(d.paste_base, PasteBase::Cursor);
        assert_eq!(d.collision, CollisionStrategy::Skip);
        assert!(d.also_write_text);
    }

    #[test]
    fn roundtrip_json() {
        let s = Settings {
            collision: CollisionStrategy::ShiftDown,
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&j).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn config_path_shape() {
        let p = Settings::config_path(std::path::Path::new(r"C:\ProgramData\aviutl2"));
        assert!(p.ends_with(r"object_clipboard\config.json") || p.ends_with("object_clipboard/config.json"));
    }
}
