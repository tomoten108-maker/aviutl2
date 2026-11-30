//! 貼り付けのロジック（要件書 FR-02）。ホスト非依存（`EditSection` に対して動作）。
//!
//! **すべての生成を単一の EditSection 内で行うこと**（NFR-02: Undo 1 操作）。
//! パース失敗時は呼び出し側で弾き、ここには到達させない（プロジェクト無変更）。

use crate::geometry::{self, Anchor, RelPos};
use crate::host::EditSection;
use crate::payload::{Objects, Payload};
use crate::settings::CollisionStrategy;

pub struct PasteOutcome {
    pub created: usize,
    pub skipped: usize,
    /// スキップされた相対レイヤー（UI 表記へは呼び出し側で +1）。
    pub skipped_layers: Vec<i32>,
    pub aborted: bool,
}

/// 貼り付け基準位置（絶対・0 始まり）を受け取り、ペイロードを配置する。
///
/// フェーズ1: `Objects::Individual` を 1 個ずつ配置。衝突は通知のみ（Skip 相当）。
/// フェーズ2: `Objects::Merged` を一発配置（S3）＋衝突戦略 shift_down/abort。
pub fn paste(
    section: &mut impl EditSection,
    payload: &Payload,
    base: Anchor,
    strategy: CollisionStrategy,
    select_after: bool,
) -> PasteOutcome {
    match &payload.objects {
        Objects::Merged { merged_alias } => paste_merged(section, merged_alias, base, select_after),
        Objects::Individual(entries) => {
            let rels: Vec<RelPos> = entries
                .iter()
                .map(|e| RelPos {
                    layer_offset: e.layer_offset,
                    frame_offset: e.frame_offset,
                    length: e.length,
                })
                .collect();
            paste_individual(section, entries, &rels, base, strategy, select_after)
        }
    }
}

fn paste_merged(
    section: &mut impl EditSection,
    merged_alias: &str,
    base: Anchor,
    select_after: bool,
) -> PasteOutcome {
    // マルチ alias は 1 回の create で全生成（plugin2.h:168）。相対位置は alias 内に内包。
    match section.create_from_alias(merged_alias, base.layer, base.frame, 0) {
        Some(created) => {
            if select_after {
                section.set_focus(&created);
            }
            PasteOutcome { created: 1, skipped: 0, skipped_layers: vec![], aborted: false }
        }
        None => PasteOutcome { created: 0, skipped: 1, skipped_layers: vec![base.layer], aborted: false },
    }
}

fn paste_individual(
    section: &mut impl EditSection,
    entries: &[crate::payload::ObjectEntry],
    rels: &[RelPos],
    base: Anchor,
    strategy: CollisionStrategy,
    select_after: bool,
) -> PasteOutcome {
    let mut created = 0usize;
    let mut skipped = 0usize;
    let mut skipped_layers = Vec::new();
    let mut last_created = None;

    for (entry, rel) in entries.iter().zip(rels) {
        let (mut layer, frame) = geometry::to_absolute(*rel, base);

        // 衝突処理。
        if section.is_occupied(layer, frame) {
            match strategy {
                CollisionStrategy::Skip => {
                    skipped += 1;
                    skipped_layers.push(layer);
                    continue;
                }
                CollisionStrategy::Abort => {
                    // NOTE: 実ホストでは同一 EditSection 全体が Undo 1 単位なので、
                    // ここで return せず「呼び出し側が EditSection を失敗扱いにしてロールバック」する設計にする。
                    return PasteOutcome {
                        created,
                        skipped: skipped + 1,
                        skipped_layers,
                        aborted: true,
                    };
                }
                CollisionStrategy::ShiftDown => {
                    let mut placed = false;
                    while layer < section.layer_max() {
                        layer += 1;
                        if !section.is_occupied(layer, frame) {
                            placed = true;
                            break;
                        }
                    }
                    if !placed {
                        skipped += 1;
                        skipped_layers.push(layer);
                        continue;
                    }
                }
            }
        }

        match section.create_from_alias(&entry.alias, layer, frame, entry.length) {
            Some(c) => {
                created += 1;
                last_created = Some(c);
            }
            None => {
                skipped += 1;
                skipped_layers.push(layer);
            }
        }
    }

    if select_after {
        if let Some(c) = &last_created {
            section.set_focus(c);
        }
    }

    PasteOutcome { created, skipped, skipped_layers, aborted: false }
}
