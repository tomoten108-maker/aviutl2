# Spike Findings (事前調査結果)

要件定義書 §9 のスパイク項目に対する調査結果。
「確定できたこと」と「実機(GUI)で検証が必要なこと」を分けて記録する。

- SDK: `aviutl2_sdk/plugin2.h`, `aviutl2_sdk/config2.h`（作業フォルダに同梱）
- ラッパ: `aviutl2-rs`（`sevenc-nanashi/aviutl2-rs`、main を静的読解）
- 調査日: 2026-08-09（ヘッダ＋Rustソース＋実サンプル `.aup2` の静的読解。実機GUI検証は未実施）

凡例: ✅ 確定 / ⚠️ 要実機(GUI)検証 / ❌ 想定と異なる（要件書の修正が必要）

> **サマリ**: 実機GUIが要るのは実質 **4 点だけ**に絞り込めた（S3配置セマンティクス / S2の単体alias形状・グループ表現 / S6ショートカット自動登録 / S7 length）。
> それ以外（メニュー登録・読取/編集セクション・エイリアス取得/生成・相対位置・中間点・マージ手段）は確定。

---

## S1: `.aux2` エントリ・メニュー登録 — ✅ 確定（生SDK＋Rust API 両方）

生SDK（`plugin2.h`）: `RegisterPlugin`(必須)/`RequiredVersion`/`InitializePlugin`/`UninitializePlugin`/`InitializeLogger`/`InitializeConfig`。
右クリックメニューは `HOST_APP_TABLE::register_object_menu` / `register_layer_menu`（`name` に `\` で多階層）。

`aviutl2-rs` 高レベル API（`examples/local-alias-plugin/src/lib.rs`, `crates/aviutl2/src/generic/binding/host_app.rs`）:

```rust
#[aviutl2::plugin(GenericPlugin)]
pub struct Plugin { /* ... */ }
aviutl2::register_generic_plugin!(Plugin);

impl aviutl2::generic::GenericPlugin for Plugin {
    fn new(info: aviutl2::AviUtl2Info) -> AnyResult<Self> { /* ロガー初期化など */ }
    fn plugin_info(&self) -> aviutl2::generic::GenericPluginTable { /* name, information */ }
    fn register(&mut self, registry: &mut aviutl2::generic::HostAppHandle) {
        EDIT_HANDLE.init(registry.create_edit_handle());   // GlobalEditHandle
        registry.register_menus::<Plugin>();
    }
    // on_project_load / on_project_save も任意で実装可（NFR: 保存往復 T-42）
}

#[aviutl2::generic::menus]
impl Plugin {
    #[object(name = "プラグイン\\オブジェクトをクリップボードにコピー")]
    fn menu_copy(&mut self) -> AnyResult<()> { /* ... */ }
}
```

- **サブメニュー**: `register_object_menu`/`register_layer_menu`/`register_edit_menu` は
  ドキュメントに「名前に `\\` を含めるとサブメニューとして登録されます」と明記 → **FR-03-a「プラグイン配下」確定**。
- **メニューコールバックは `Fn()`**（編集セクションは渡されない）。本体で `EDIT_HANDLE.call_read_section` /
  `call_edit_section` を呼ぶ（下記 S9）。
- コールバックは `catch_unwind` でパニック捕捉＋ログ出力される → **プラグイン内パニックで AviUtl2 は落ちない**（T-27/T-28 に有利）。

## S2: `get_object_alias()` の網羅性 — ✅ 位置・中間点は確定 / ⚠️ 単体形状・グループ表現は要検証

実サンプル `crates/aviutl2-alias/test_assets/tracks.aup2` で **オブジェクトの実フォーマット**を確認:

```
[0]
layer=0                 ← 絶対レイヤー
focus=1
frame=0,80              ← start,end
[0.0]
effect.name=test_tracks
Track1=0,0,____@test_track,0
...
[0.1]
effect.name=標準描画
X=0.00 ...
[1]
layer=1
frame=0,36,80           ← 3値 = 中間点(36)あり！ → 中間点はエイリアスに含まれる
[1.0] ...
```

- ✅ **位置（frame）と中間点はエイリアス内に格納**される（`frame=start[,mid...],end`）。時間制御・トラック値も同様。
  → 要件書 T-03(中間点)/T-04(時間制御) はエイリアス往復で再現できる見込み。
- ✅ **単体エイリアスの実形状を確定**（実サンプル `スーパーゲ制デーテキスト.object`）:
  ```
  [Object]            ← トップは [0] ではなく [Object]
  frame=0,1639        ← start,end。0始まりに正規化されている
  [Object.0]
  effect.name=テキスト …
  [Object.1]
  effect.name=標準描画 …
  ```
  - **単体は `[Object]` 形式**（プロジェクト内 `.aup2` の `[0]` 配列形式とは別）。`get_object_alias()` はこの形を返すとみられる。
  - **`layer=` フィールドが無い** → レイヤーは `create_object_from_alias` の `layer` 引数で外部指定。
  - `frame` が 0 始まりに正規化 → 絶対位置は API 引数側。
  - → 単体貼り付けは `[Object]` をそのまま `create_object_from_alias` に渡すだけ（`local-alias-plugin` と同一）。
- ✅ **複数選択の実形状を確定**（実サンプル `ウィッシュリスト.object`、別レイヤー・別フレームの3個）:
  ```
  [0]
  layer=1               ← 絶対レイヤー
  frame=1477,1613       ← 絶対フレーム（0始まりでない）
  [0.0] …
  [1]
  layer=0
  frame=1477,1488,1613  ← 中間点(1488)付き・絶対フレーム
  [1.0] / [1.1] …
  [2]
  layer=2
  frame=1477,1488,1613
  [2.0] / [2.1] …
  ```
  - **複数 = 配列形式 `[0],[1],[2]`**（`.aup2` と同じ / `iter_subtables_as_array` に一致）。
  - **`layer` も `frame` も絶対値**（単体 `[Object]` 形＝layer無し・frame 0始まり、とは別方式）。
  - キーフレーム値も保持（`拡大率=1000,500,500,直線移動,0` / `透明度=100,0,0,直線移動,0`）→ T-03/T-04 再現可能。
- ⚠️ 残（任意）: **グループ化した状態**の複数選択 alias にグループ関係が現れるか（S5。未サンプル）。

## S3: 貼り付け方式 — ✅ 決定: 「1オブジェクトずつ単体 `[Object]` 形で貼る」を主採用

2 サンプルの比較で判明した決定的事実:
- **単体 `[Object]` 形は layer 無し・frame 0始まり** → `create_object_from_alias(alias, layer, frame, 0)` の
  **引数だけで配置が完全に決まる**（配置セマンティクスが明確、実機確認不要）。
- 複数配列 `[0],[1]` 形は layer/frame が**絶対** → 引数との相互作用が曖昧（これが唯一の実機依存だった）。

→ **方式決定: コピーは各選択オブジェクトを `get_object_alias()`（=`[Object]` 形）で個別取得し、
  貼り付けは 1 個ずつ `create_object_from_alias` で配置する。** 利点:
1. 配置が確定仕様（引数=絶対位置）で **S3 の実機確認が不要**。
2. **衝突戦略（skip/shift_down/abort）をオブジェクト単位で制御可能**（FR-02.2）。一発マージは全か無か。
3. グループ関係はどのみち API 非公開（S5）→ マージ方式の利点なし。

- 相対位置保持: コピー時に各オブジェクトの `get_object_layer_frame()`(絶対) から
  アンカー=最小(layer,start) を求め、各 `(layer-anchorL, start-anchorF)` を保存。
  貼付時 `target=(base+offset)` で個別配置（`src/geometry.rs` 実装済み・テスト済み）。
- `aviutl2-alias::Table`（完全ラウンドトリップ）は、テキスト経由互換ペースト(FR-04)や将来のマージ方式で使える。
- ⚠️ 軽微: 複数選択時に `get_object_alias(handle)` が **単体 `[Object]` 形を返すか**（配列 `[N]` でなく）を実機で1回確認。
  実装は両形に防御的に対応する（先頭が `[Object]` ならそのまま／`[N]` 配列なら分解）。

## S4: レイヤー/フレーム取得・基準位置 — ✅ 確定（Rust API 具体名まで）

`crates/aviutl2/src/generic/binding/edit_section.rs`:
- `ReadSection::get_selected_objects() -> Vec<ObjectHandle>`（`get_selected_object_num`+`get_selected_object` を内包）
- `get_object_layer_frame(obj) -> ObjectLayerFrame { layer, start, end }`（usize, 0始まり）
- `get_object_alias(obj) -> String` / `get_object_alias_parsed(obj) -> aviutl2_alias::Table`（feature `aviutl2-alias`）
- `get_object_name(obj) -> Option<String>`
- `find_object_after(layer, frame) -> Option<ObjectHandle>`（衝突検出 FR-02.2）
- `get_mouse_layer_frame() -> Option<LayerFrameData>`（**カーソル位置基準 FR-02.1 に使用**）
- `EditSection.info: EditInfo { frame, layer, frame_max, layer_max, ... }`（現在フレーム基準）

## S5: グループ化 API — ❌ 専用 API なし（FR-01-c 見直し・要件書どおり best-effort）

- `EditSection`/`EditHandle` に**オブジェクトのグループ ID を取得/設定する API は無い**
  （`TRACK_INFO.group_*` や `get_object_track_group_names` はトラックバー用で無関係）。
- ⚠️ グループ化やグループ制御/カメラ制御が、複数選択コピー時に **alias 配列の別エントリとして現れるか**は実機確認。
  現れるなら「選択範囲まるごと」コピー＝グループ関係も alias 経由で保持できる（S3 の丸ごと往復）。
- 保持不可と判明したら FR-01-c を「非対応」明記（要件書 §2.2/§6.3 の方針）。
- → **JSON の個別 `group_id` は不要**（マージ alias に内包される）。

## S6: 右クリックメニュー＋ショートカット — ✅ メニュー(サブメニュー含む)確定 / ⚠️ ショートカット自動登録は実機

- メニュー・サブメニューは S1 で確定。
- ⚠️ 登録メニューが `設定 → ショートカットキーの設定` に自動で現れるか（FR-03-b）は実機確認。

## S7: `create_object_from_alias` の `length` — ✅ 仕様確定 / ⚠️ 実挙動1回確認

- ラッパ doc:「`length` はエイリアスにフレーム情報が無い場合に利用」。alias に `frame=` があるので通常 `0`/任意でよい見込み。
  例(`local-alias-plugin`)は `length=1` を渡している。⚠️ 長さ・中間点が保たれるか実機で 1 回確認。

## S8: 設定の永続化 — ❌ `config2.h` は保存機構ではない（要件書 §4.5 修正）

- `config2.h::CONFIG_HANDLE` は `app_data_path` と 言語(`translate`/`get_language_text`) と style.conf 読取のみ。
- → **設定は `app_data_path` 配下の自前ファイル（`object_clipboard/config.json`）に永続化**（`src/settings.rs` 実装済み）。
- （`aviutl2-rs` 側の config ラッパ `crates/aviutl2/src/config.rs` は未精読。app_data_path 取得口は実装時に確認。）

## S9: `aviutl2-rs` 流用度 — ✅ 高い（読取/編集セクションまで確定）

`crates/aviutl2/src/generic/binding/edit_handle.rs`:
- `GlobalEditHandle`（`static`）を `register()` で `init` → 以降 `EDIT_HANDLE.call_read_section(|rs| ...)`
  / `call_edit_section(|es| ...)` で読取/編集。**編集は 1 コールバック＝1 Undo**（NFR-02）。
- クレート: `aviutl2`（高レベル）/ `aviutl2-sys`（1:1）/ `aviutl2-alias`（.aup2/.object の Table）/
  `aviutl2-macros` / `aviutl2-eframe`（設定 UI）。
- 流用で済む: メニュー登録・読取/編集セクション・エイリアス取得/生成・Table パース/シリアライズ。
  **新規実装**: クリップボード I/O・相対位置正規化・マルチ alias マージ・JSON エンベロープ（いずれも純Rust・テスト可能）。

---

## 設計への反映（更新）

1. **貼り付け = 個別配置(`Individual`)方式を主採用**（§5.3 マージは不採用。理由は S3）。
   コピーは各オブジェクトの `[Object]` 単体 alias + 相対 (layer,frame) オフセットを JSON に格納。
   マージ方式は将来オプション（`aviutl2-alias::Table` で配列再インデックス＋layer/frame シフトが可能）。
2. **`group_id` フィールドは不要**（S5: 専用 API なし。グループは alias 内包の範囲で best-effort）。
3. **コピー=`call_read_section`／貼り付け・切り取り=`call_edit_section`**（S9）。メニューは `#[object(name="プラグイン\\…")]`。
4. **設定は `app_data_path` 配下の自前 JSON**（S8）。
5. **中間点・時間制御・トラック値はエイリアスに内包**され往復で再現（S2）。

## 実機(GUI)で埋める残り（大幅に縮小。多くは実装後の動作確認で足りる）

- ✅ 単体エイリアス形状（`スーパーゲ制デーテキスト.object`）— 済
- ✅ 複数選択エイリアス形状（`ウィッシュリスト.object`）— 済
- ✅ S3 確定（MVP 実機）: 単体 `get_object_alias` は 0 始まり `[Object]` 形を返し、`create_object_from_alias`
  の layer/frame 引数で配置される。単体コピペ・**プロセス間コピペ**・Ctrl+Z 1 回戻しを確認済み。
- ⚠️ フェーズ2で確認: **複数**選択の相対位置保持配置（個別方式で実装するが実機未確認）。
- ⚠️ フェーズ2で確認: 中間点・長さの往復再現（S7。単体では位置・内容一致を確認済み、複数/中間点付きは未）。
- ✅ S6 確定（実機）: **編集メニュー登録（`#[edit(...)]` = `register_edit_menu`）したコマンドは
  「設定 → ショートカットキーの設定」に現れ、割り当て可能**。右クリック(object/layer)メニューだけでは
  ショートカット設定に出ないため、編集メニューにも登録するのが必須。標準コピー/貼り付けの割り当てを
  外して Ctrl+C / Ctrl+V を本プラグインへ割り当て可能（競合なしで置換）。
- ⚠️ 任意: **グループ化した**複数選択の alias にグループ関係が出るか（S5。出れば best-effort 保持を検討）。
