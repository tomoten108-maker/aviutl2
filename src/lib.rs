//! ObjectClipboard — AviUtl2 プロセス間オブジェクトコピー＆ペースト（汎用プラグイン .aux2）。
//!
//! アーキテクチャ:
//! - `payload`    : クリップボードの JSON エンベロープ（§5.2/§5.3）。純粋・テスト済み。
//! - `geometry`   : 相対位置の正規化（FR-01-b）。純粋・テスト済み。
//! - `settings`   : 設定の永続化（§4.5, S8 の是正あり）。純粋・テスト済み。
//! - `clipboard`  : Win32 クリップボード I/O（§5.1/NFR-04）。
//! - `host`       : ホスト編集セクションの抽象境界（`plugin2.h` と 1:1）。copy/paste はこの上で動く。
//! - `copy`/`paste`: ホスト非依存のコア・ロジック。テスト済み。
//! - 本ファイル    : 汎用プラグインのエントリ／メニュー登録／`host` トレイトの実装（aviutl2-rs 委譲）。
//!
//! フェーズ1(MVP): 右クリックメニューからのコピー／貼り付け。貼り付け基準=現在フレーム＋現在レイヤー。
//! 衝突は Skip（失敗を通知）。設定 UI なし。

pub mod clipboard;
pub mod copy;
pub mod geometry;
pub mod host;
pub mod paste;
pub mod payload;
pub mod settings;

use aviutl2::generic::{
    EditSection, GenericPlugin, GenericPluginTable, GlobalEditHandle, HostAppHandle, ObjectHandle,
    ReadSection,
};
use aviutl2::{lprintln, AnyResult, AviUtl2Info};

use crate::geometry::{AbsPos, Anchor};
use crate::host::{CreatedRef, EditSection as HostEditTrait, ReadSection as HostReadTrait};
use crate::settings::Settings;

/// 編集ハンドル（グローバル）。`register()` で初期化し、メニュー処理から読取/編集セクションを呼ぶ。
static EDIT_HANDLE: GlobalEditHandle = GlobalEditHandle::new();

#[aviutl2::plugin(GenericPlugin)]
pub struct ObjectClipboardPlugin {
    settings: Settings,
    /// コピー元の本体バージョン（NFR-08 の不一致警告用）。
    app_version: String,
}

impl GenericPlugin for ObjectClipboardPlugin {
    fn new(info: AviUtl2Info) -> AnyResult<Self> {
        Ok(ObjectClipboardPlugin {
            settings: Settings::default(),
            app_version: format!("{:?}", info.version),
        })
    }

    fn plugin_info(&self) -> GenericPluginTable {
        GenericPluginTable {
            name: "ObjectClipboard".to_string(),
            information: format!("ObjectClipboard v{} / cross-process object copy & paste", env!("CARGO_PKG_VERSION")),
        }
    }

    fn register(&mut self, registry: &mut HostAppHandle) {
        EDIT_HANDLE.init(registry.create_edit_handle());
        registry.register_menus::<ObjectClipboardPlugin>();
        lprintln!("ObjectClipboard: registered (v{})", env!("CARGO_PKG_VERSION"));
    }
}

#[aviutl2::generic::menus]
impl ObjectClipboardPlugin {
    /// コピー（編集メニュー登録）。
    /// 編集メニュー（プラグイン配下）に表示され、**設定 → ショートカットキーの設定**で割り当て可能。
    /// SDK にホットキー API は無いため、キー割り当ては利用者が設定画面で行う（既定キーは付けられない）。
    /// 右クリック(object/layer)メニューは利用者要望により廃止（ショートカット運用に一本化）。
    #[edit(name = "プラグイン\\オブジェクトをクリップボードにコピー")]
    fn edit_copy(&mut self) -> AnyResult<()> {
        self.copy_and_notify();
        Ok(())
    }

    /// 貼り付け（編集メニュー登録）。ショートカット割り当て用。
    #[edit(name = "プラグイン\\オブジェクトをクリップボードから貼り付け")]
    fn edit_paste(&mut self) -> AnyResult<()> {
        self.paste_and_notify();
        Ok(())
    }
}

impl ObjectClipboardPlugin {
    /// コピーを実行し、結果を非侵襲にログ通知する（複数メニューから共用）。
    fn copy_and_notify(&mut self) {
        match self.run_copy() {
            Ok(msg) => lprintln!("ObjectClipboard: {msg}"),
            Err(e) => lprintln!(error, "ObjectClipboard: copy failed: {e:#}"),
        }
    }

    /// 貼り付けを実行し、結果を非侵襲にログ通知する（複数メニューから共用）。
    fn paste_and_notify(&mut self) {
        match self.run_paste() {
            Ok(msg) => lprintln!("ObjectClipboard: {msg}"),
            Err(e) => lprintln!(error, "ObjectClipboard: paste failed: {e:#}"),
        }
    }

    /// FR-01: 選択オブジェクトをクリップボードへコピー。
    fn run_copy(&mut self) -> AnyResult<String> {
        let app_version = self.app_version.clone();

        // 読み取り専用セクションで選択を収集し、ペイロードを構築する（プロジェクト無変更）。
        // 診断のため選択数も返す。
        let (result, selected) =
            EDIT_HANDLE.call_read_section(move |rs| -> AnyResult<(Option<copy::CopyResult>, usize)> {
                let handles = rs.get_selected_objects().unwrap_or_default();
                let selected = handles.len();
                let source = payload::Source {
                    pid: std::process::id(),
                    project_path: None,
                    scene_name: rs.get_scene_name().ok(),
                    app_version: Some(app_version),
                };
                let adapter = HostReadAdapter { rs, handles };
                Ok((copy::build_payload(&adapter, source)?, selected))
            })??;

        match result {
            Some(cr) => {
                let json = cr.payload.to_json()?;
                let text = if self.settings.also_write_text {
                    Some(cr.text_form.as_str())
                } else {
                    None
                };
                clipboard::write(&json, text)?;
                Ok(format!("copied {} object(s)", cr.object_count))
            }
            // 選択が 0：何もせずクリップボードも変更しない（FR-01 / T-20）。
            None => Ok(format!("nothing to copy (selected = {selected})")),
        }
    }

    /// FR-02: クリップボードから貼り付け。
    fn run_paste(&mut self) -> AnyResult<String> {
        // クリップボード I/O は編集セクションの外で行う（Win32）。
        let json = match clipboard::read_custom()? {
            Some(j) => j,
            None => return Ok("no ObjectClipboard data on the clipboard".to_string()), // T-21
        };

        // パース失敗時はプロジェクトを一切変更しない（NFR-01 / T-23）。
        let payload = match payload::Payload::from_json(&json) {
            Ok(p) => p,
            Err(e) => return Ok(format!("could not parse clipboard data: {e}")),
        };

        let select_after = self.settings.select_after_paste;
        let strategy = self.settings.collision; // MVP 既定: Skip

        // すべての生成を単一の編集セクションで行う（NFR-02: Undo 1 操作 / T-25）。
        let outcome = EDIT_HANDLE.call_edit_section(move |edit_section| {
            let es: &EditSection = edit_section;
            // MVP: 基準 = 現在フレーム＋現在選択レイヤー。
            let base = Anchor {
                layer: es.info.layer as i32,
                frame: es.info.frame as i32,
            };
            let layer_max = es.info.layer_max as i32;
            let mut adapter = HostEditAdapter {
                es,
                created: Vec::new(),
                layer_max,
            };
            paste::paste(&mut adapter, &payload, base, strategy, select_after)
        })?;

        if outcome.skipped == 0 {
            Ok(format!("pasted {} object(s)", outcome.created))
        } else {
            Ok(format!(
                "pasted {} object(s), skipped {} (collision)",
                outcome.created, outcome.skipped
            ))
        }
    }
}

aviutl2::register_generic_plugin!(ObjectClipboardPlugin);

// ===========================================================================
// host トレイトの実装（aviutl2-rs の Read/EditSection へ委譲）
// ===========================================================================

/// `call_read_section` の `ReadSection` を `host::ReadSection` に適合させるアダプタ（コピー用）。
struct HostReadAdapter<'a> {
    rs: &'a ReadSection,
    handles: Vec<ObjectHandle>,
}

impl HostReadTrait for HostReadAdapter<'_> {
    fn selected_count(&self) -> i32 {
        self.handles.len() as i32
    }
    fn selected_pos(&self, index: i32) -> Option<AbsPos> {
        let h = self.handles.get(usize::try_from(index).ok()?)?;
        let lf = self.rs.get_object_layer_frame(*h).ok()?;
        Some(AbsPos {
            layer: lf.layer as i32,
            start: lf.start as i32,
            end: lf.end as i32,
        })
    }
    fn selected_alias(&self, index: i32) -> Option<String> {
        let h = self.handles.get(usize::try_from(index).ok()?)?;
        self.rs.get_object_alias(*h).ok()
    }
    fn selected_name(&self, index: i32) -> Option<String> {
        let h = self.handles.get(usize::try_from(index).ok()?)?;
        self.rs.get_object_name(*h).ok().flatten()
    }
    // 以下はコピー処理では未使用（貼り付け基準の決定に使う想定）。
    fn current_frame(&self) -> i32 {
        0
    }
    fn current_layer(&self) -> i32 {
        0
    }
    fn layer_max(&self) -> i32 {
        i32::MAX
    }
    fn mouse_layer_frame(&self) -> Option<(i32, i32)> {
        None
    }
}

/// `call_edit_section` の `EditSection` を `host::EditSection` に適合させるアダプタ（貼り付け用）。
struct HostEditAdapter<'a> {
    es: &'a EditSection,
    created: Vec<ObjectHandle>,
    layer_max: i32,
}

impl HostReadTrait for HostEditAdapter<'_> {
    fn selected_count(&self) -> i32 {
        0
    }
    fn selected_pos(&self, _index: i32) -> Option<AbsPos> {
        None
    }
    fn selected_alias(&self, _index: i32) -> Option<String> {
        None
    }
    fn selected_name(&self, _index: i32) -> Option<String> {
        None
    }
    fn current_frame(&self) -> i32 {
        self.es.info.frame as i32
    }
    fn current_layer(&self) -> i32 {
        self.es.info.layer as i32
    }
    fn layer_max(&self) -> i32 {
        self.layer_max
    }
    fn mouse_layer_frame(&self) -> Option<(i32, i32)> {
        self.es
            .get_mouse_layer_frame()
            .ok()
            .flatten()
            .map(|lf| (lf.layer as i32, lf.frame as i32))
    }
}

impl HostEditTrait for HostEditAdapter<'_> {
    fn is_occupied(&self, _layer: i32, _frame: i32) -> bool {
        // MVP(Skip): 厳密な占有判定はせず、create の失敗を衝突として扱う。
        // shift_down 実装時に find_object_after ベースの判定へ差し替える（フェーズ2）。
        false
    }

    fn create_from_alias(
        &mut self,
        alias: &str,
        layer: i32,
        frame: i32,
        length: i32,
    ) -> Option<CreatedRef> {
        let l = layer.max(0) as usize;
        let f = frame.max(0) as usize;
        let len = length.max(0) as usize;
        match self.es.create_object_from_alias(alias, l, f, len) {
            Ok(handle) => {
                self.created.push(handle);
                Some(CreatedRef(self.created.len() - 1))
            }
            Err(_) => None, // 衝突 or 不正な alias → スキップ扱い
        }
    }

    fn set_focus(&mut self, created: &CreatedRef) {
        if let Some(handle) = self.created.get(created.0) {
            let _ = self.es.set_focus_object(Some(*handle));
        }
    }

    fn delete_selected(&mut self, _index: i32) {
        // 切り取り（FR-06）実装時に対応（フェーズ2）。
    }
}
