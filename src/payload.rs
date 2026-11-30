//! クリップボードに格納する JSON エンベロープ（要件書 §5.2 / §5.3）。
//!
//! S3（`create_object_from_alias` のマルチオブジェクト対応）が確定したため、
//! `objects` は「1 個のマルチオブジェクト alias」を保持する設計を基本とする。
//! 互換のため個別オブジェクト配列も表現できるようにしておく。

use serde::{Deserialize, Serialize};

/// フォーマット識別子。`format` フィールドの固定値。
pub const FORMAT_ID: &str = "aviutl2-object-clipboard";

/// 現在のペイロードバージョン。破壊的変更のたびにインクリメントする。
/// これ **以外** の version を読んだら貼り付けを拒否する（要件書 §5.2）。
pub const FORMAT_VERSION: u32 = 1;

/// Windows クリップボードに登録するカスタムフォーマット名（要件書 §5.1）。
pub const CLIPBOARD_FORMAT_NAME: &str = "AviUtl2ObjectClipboard";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    pub format: String,
    pub version: u32,
    pub source: Source,
    /// コピー時のアンカー（最小レイヤー・最小開始フレーム）。0 始まり（SDK 準拠）。
    pub anchor: Anchor,
    pub objects: Objects,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub pid: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_name: Option<String>,
    /// 本体バージョン。貼り付け時に現在と不一致なら警告（NFR-08）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Anchor {
    pub layer: i32,
    pub frame: i32,
}

/// オブジェクトの格納形式。
/// - `Merged`: マルチオブジェクト alias を 1 本で保持（推奨・§5.3）。
/// - `Individual`: 1 オブジェクトずつ（S3 が実機で否定された場合のフォールバック・§5.2）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Objects {
    Merged { merged_alias: String },
    Individual(Vec<ObjectEntry>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectEntry {
    /// アンカーからの相対レイヤー（正規化済み・レイヤー昇順→開始フレーム昇順）。
    pub layer_offset: i32,
    /// アンカーからの相対開始フレーム。
    pub frame_offset: i32,
    /// フレーム長。0 で自動（S7）。
    pub length: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `get_object_alias()` の戻り値そのまま（UTF-8）。
    pub alias: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PayloadError {
    #[error("JSON parse failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unexpected format id: {0:?}")]
    BadFormat(String),
    #[error("unsupported payload version: {0}")]
    UnsupportedVersion(u32),
}

impl Payload {
    pub fn to_json(&self) -> Result<String, PayloadError> {
        Ok(serde_json::to_string(self)?)
    }

    /// パースし、フォーマット ID と version を検証する。
    /// **未知の version / 不正なフォーマットは拒否し、呼び出し側はプロジェクトを一切変更しないこと。**
    pub fn from_json(s: &str) -> Result<Self, PayloadError> {
        let p: Payload = serde_json::from_str(s)?;
        if p.format != FORMAT_ID {
            return Err(PayloadError::BadFormat(p.format));
        }
        if p.version != FORMAT_VERSION {
            return Err(PayloadError::UnsupportedVersion(p.version));
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Payload {
        Payload {
            format: FORMAT_ID.to_string(),
            version: FORMAT_VERSION,
            source: Source {
                pid: 12345,
                project_path: Some(r"C:\work\foo.aup2".to_string()),
                scene_name: Some("Root".to_string()),
                app_version: Some("2.0beta50".to_string()),
            },
            anchor: Anchor { layer: 3, frame: 120 },
            objects: Objects::Merged {
                merged_alias: "[Object]\n[Object.0]\neffect.name=テキスト\n".to_string(),
            },
        }
    }

    #[test]
    fn roundtrip_merged() {
        let json = sample().to_json().unwrap();
        let back = Payload::from_json(&json).unwrap();
        assert_eq!(back.version, FORMAT_VERSION);
        assert_eq!(back.anchor.frame, 120);
        matches!(back.objects, Objects::Merged { .. });
    }

    #[test]
    fn rejects_unknown_version() {
        let mut p = sample();
        p.version = 999;
        let json = p.to_json().unwrap();
        assert!(matches!(
            Payload::from_json(&json),
            Err(PayloadError::UnsupportedVersion(999))
        ));
    }

    #[test]
    fn rejects_bad_format() {
        let json = r#"{"format":"nope","version":1,"source":{"pid":1},"anchor":{"layer":0,"frame":0},"objects":{"merged_alias":""}}"#;
        assert!(matches!(
            Payload::from_json(json),
            Err(PayloadError::BadFormat(_))
        ));
    }
}
