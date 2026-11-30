//! ホスト（AviUtl2）の編集セクションに対する抽象境界。
//!
//! 実際の呼び出しは `aviutl2-rs` の `EDIT_SECTION` ラッパへ委譲するが、
//! コピー／貼り付けのロジックをホスト非依存にしてユニットテスト可能にするため、
//! 必要な操作だけをトレイトとして切り出す。`plugin2.h` の各関数に 1:1 対応。

use crate::geometry::AbsPos;

/// 読み取り用セクション（`call_read_section` 相当）。コピーで使用。
pub trait ReadSection {
    /// `get_selected_object_num()`
    fn selected_count(&self) -> i32;
    /// `get_selected_object(index)` → `get_object_layer_frame()`（0 始まり）
    fn selected_pos(&self, index: i32) -> Option<AbsPos>;
    /// `get_object_alias(object)`（UTF-8、.object と同形式）
    fn selected_alias(&self, index: i32) -> Option<String>;
    /// `get_object_name(object)`（標準名なら None）
    fn selected_name(&self, index: i32) -> Option<String>;
    /// `EDIT_INFO.frame` / `.layer`（現在カーソル位置、0 始まり）
    fn current_frame(&self) -> i32;
    fn current_layer(&self) -> i32;
    /// `EDIT_INFO.layer_max`
    fn layer_max(&self) -> i32;
    /// `get_mouse_layer_frame()` → 右クリック位置（レイヤー編集上なら Some）
    fn mouse_layer_frame(&self) -> Option<(i32, i32)>;
}

/// 編集用セクション（`call_edit_section` 相当・単一 Undo）。貼り付け／切り取りで使用。
pub trait EditSection: ReadSection {
    /// `find_object(layer, frame)` → 何かあれば true（衝突検出）
    fn is_occupied(&self, layer: i32, frame: i32) -> bool;
    /// `create_object_from_alias(alias, layer, frame, length)` → 成功で不透明トークン、失敗（衝突/不正）で None。
    /// マルチオブジェクト alias の場合は全て生成され先頭を表すトークンを返す（plugin2.h:168）。
    fn create_from_alias(&mut self, alias: &str, layer: i32, frame: i32, length: i32) -> Option<CreatedRef>;
    /// `set_focus_object(object)` 相当。生成物を選択状態にする。
    fn set_focus(&mut self, created: &CreatedRef);
    /// `delete_object(object)` 相当（切り取り用。**ここで作った物は消さないこと**）。
    fn delete_selected(&mut self, index: i32);
}

/// `create_from_alias` が返す不透明ハンドル参照（EDIT_SECTION コールバック外へ持ち出さないこと）。
#[derive(Debug, Clone)]
pub struct CreatedRef(pub usize);
