//! 相対位置の正規化（要件書 FR-01-b）。ホスト非依存の純粋ロジック → ユニットテスト対象。
//!
//! コピー時: 選択オブジェクト群の最小レイヤー・最小開始フレームをアンカーとし、
//!           各オブジェクトを相対オフセットに変換。レイヤー昇順→開始フレーム昇順で正規化。

/// SDK から取得した 1 オブジェクトの絶対位置（0 始まり）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbsPos {
    pub layer: i32,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub layer: i32,
    pub frame: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelPos {
    pub layer_offset: i32,
    pub frame_offset: i32,
    /// フレーム長（end - start）。0 で自動配置に委ねたい場合は呼び出し側で判断。
    pub length: i32,
}

/// 絶対位置群からアンカーを求める（最小レイヤー・最小開始フレーム）。空なら None。
pub fn compute_anchor(items: &[AbsPos]) -> Option<Anchor> {
    let layer = items.iter().map(|p| p.layer).min()?;
    let frame = items.iter().map(|p| p.start).min()?;
    Some(Anchor { layer, frame })
}

/// インデックス列を「レイヤー昇順 → 開始フレーム昇順」で並べ替えた順序を返す。
/// （呼び出し側で alias 等を同じ順序に並べ替えて再現性を担保する。）
pub fn normalized_order(items: &[AbsPos]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..items.len()).collect();
    idx.sort_by(|&a, &b| {
        items[a]
            .layer
            .cmp(&items[b].layer)
            .then(items[a].start.cmp(&items[b].start))
    });
    idx
}

/// 絶対位置をアンカー基準の相対位置へ変換。
pub fn to_relative(pos: AbsPos, anchor: Anchor) -> RelPos {
    RelPos {
        layer_offset: pos.layer - anchor.layer,
        frame_offset: pos.start - anchor.frame,
        length: pos.end - pos.start,
    }
}

/// 相対位置を貼り付け基準位置へ適用して絶対位置へ戻す。
pub fn to_absolute(rel: RelPos, base: Anchor) -> (i32, i32) {
    (base.layer + rel.layer_offset, base.frame + rel.frame_offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_is_min_layer_and_min_start() {
        let items = [
            AbsPos { layer: 5, start: 200, end: 260 },
            AbsPos { layer: 3, start: 120, end: 180 },
            AbsPos { layer: 4, start: 150, end: 155 },
        ];
        assert_eq!(compute_anchor(&items), Some(Anchor { layer: 3, frame: 120 }));
    }

    #[test]
    fn order_is_layer_then_start() {
        let items = [
            AbsPos { layer: 4, start: 10, end: 20 },
            AbsPos { layer: 3, start: 50, end: 60 },
            AbsPos { layer: 3, start: 10, end: 20 },
        ];
        // layer3@10, layer3@50, layer4@10
        assert_eq!(normalized_order(&items), vec![2, 1, 0]);
    }

    #[test]
    fn relative_absolute_roundtrip() {
        let anchor = Anchor { layer: 3, frame: 120 };
        let pos = AbsPos { layer: 5, start: 200, end: 260 };
        let rel = to_relative(pos, anchor);
        assert_eq!(rel, RelPos { layer_offset: 2, frame_offset: 80, length: 60 });

        let base = Anchor { layer: 10, frame: 0 };
        assert_eq!(to_absolute(rel, base), (12, 80));
    }
}
