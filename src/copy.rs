//! コピー / 切り取りのロジック（要件書 FR-01 / FR-06）。ホスト非依存（`ReadSection` に対して動作）。

use anyhow::Result;

use crate::geometry::{self, AbsPos};
use crate::host::ReadSection;
use crate::payload::{Anchor, ObjectEntry, Objects, Payload, Source, FORMAT_ID, FORMAT_VERSION};

/// コピー結果。呼び出し側がクリップボードへ書き込む。
pub struct CopyResult {
    pub payload: Payload,
    /// CF_UNICODETEXT に併記するエイリアス本文（設定が ON のとき使用）。
    pub text_form: String,
    pub object_count: usize,
}

/// 選択オブジェクトを読み取り、正規化してペイロードを構築する。
/// 選択が 0 なら Ok(None)（何もせず終了。エラーダイアログは出さない: FR-01 手順2）。
///
/// スパイク結果（docs/spike-findings.md S3）に基づき、**個別配置(`Objects::Individual`)を主採用**する。
/// 各オブジェクトの単体 `[Object]` 形エイリアス（layer 無し・frame 0 始まり）＋相対オフセットを格納し、
/// 貼り付け時に 1 個ずつ配置する（配置が確定仕様・衝突を個別制御できるため）。
/// `Objects::Merged` は将来オプション。
pub fn build_payload(
    section: &impl ReadSection,
    source: Source,
) -> Result<Option<CopyResult>> {
    let n = section.selected_count();
    if n <= 0 {
        return Ok(None);
    }

    // 位置・エイリアス・名前を収集。
    let mut positions: Vec<AbsPos> = Vec::with_capacity(n as usize);
    let mut aliases: Vec<String> = Vec::with_capacity(n as usize);
    let mut names: Vec<Option<String>> = Vec::with_capacity(n as usize);
    for i in 0..n {
        let Some(pos) = section.selected_pos(i) else { continue };
        let Some(alias) = section.selected_alias(i) else { continue };
        positions.push(pos);
        aliases.push(alias);
        names.push(section.selected_name(i));
    }
    if positions.is_empty() {
        return Ok(None);
    }

    let anchor = geometry::compute_anchor(&positions).expect("non-empty");
    let order = geometry::normalized_order(&positions); // レイヤー昇順→開始フレーム昇順

    let mut entries: Vec<ObjectEntry> = Vec::with_capacity(order.len());
    let mut text_parts: Vec<String> = Vec::with_capacity(order.len());
    for &i in &order {
        let rel = geometry::to_relative(positions[i], anchor);
        entries.push(ObjectEntry {
            layer_offset: rel.layer_offset,
            frame_offset: rel.frame_offset,
            length: rel.length,
            name: names[i].clone(),
            alias: aliases[i].clone(),
        });
        text_parts.push(aliases[i].clone());
    }

    let payload = Payload {
        format: FORMAT_ID.to_string(),
        version: FORMAT_VERSION,
        source,
        anchor: Anchor { layer: anchor.layer, frame: anchor.frame },
        objects: Objects::Individual(entries),
    };

    Ok(Some(CopyResult {
        object_count: order.len(),
        text_form: text_parts.join("\n"),
        payload,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::AbsPos;

    struct MockRead {
        pos: Vec<AbsPos>,
        alias: Vec<String>,
    }
    impl ReadSection for MockRead {
        fn selected_count(&self) -> i32 { self.pos.len() as i32 }
        fn selected_pos(&self, i: i32) -> Option<AbsPos> { self.pos.get(i as usize).copied() }
        fn selected_alias(&self, i: i32) -> Option<String> { self.alias.get(i as usize).cloned() }
        fn selected_name(&self, _i: i32) -> Option<String> { None }
        fn current_frame(&self) -> i32 { 0 }
        fn current_layer(&self) -> i32 { 0 }
        fn layer_max(&self) -> i32 { 100 }
        fn mouse_layer_frame(&self) -> Option<(i32, i32)> { None }
    }

    fn src() -> Source {
        Source { pid: 1, project_path: None, scene_name: None, app_version: None }
    }

    #[test]
    fn empty_selection_returns_none() {
        let m = MockRead { pos: vec![], alias: vec![] };
        assert!(build_payload(&m, src()).unwrap().is_none());
    }

    #[test]
    fn normalizes_relative_positions_and_order() {
        let m = MockRead {
            pos: vec![
                AbsPos { layer: 5, start: 200, end: 260 }, // 後ろ
                AbsPos { layer: 3, start: 120, end: 180 }, // アンカー
            ],
            alias: vec!["A".into(), "B".into()],
        };
        let r = build_payload(&m, src()).unwrap().unwrap();
        assert_eq!(r.object_count, 2);
        assert_eq!(r.payload.anchor.layer, 3);
        assert_eq!(r.payload.anchor.frame, 120);
        let Objects::Individual(entries) = &r.payload.objects else { panic!() };
        // 正規化順: layer3 が先。
        assert_eq!(entries[0].alias, "B");
        assert_eq!(entries[0].layer_offset, 0);
        assert_eq!(entries[0].frame_offset, 0);
        assert_eq!(entries[1].alias, "A");
        assert_eq!(entries[1].layer_offset, 2);
        assert_eq!(entries[1].frame_offset, 80);
    }
}
