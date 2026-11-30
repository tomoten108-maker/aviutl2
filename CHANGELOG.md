# Changelog

このプロジェクトのすべての注目すべき変更を記録します。
形式は [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に準拠し、
[Semantic Versioning](https://semver.org/lang/ja/) を採用します。

## [Unreleased]

### Added
- リポジトリ雛形を作成（Rust + aviutl2-rs 構成）。
- SDK ヘッダ調査結果を `docs/spike-findings.md` に記録（S1〜S9）。
- コア・ロジックの実装とユニットテスト:
  - `payload`（JSON エンベロープ、version 検証）
  - `geometry`（相対位置の正規化）
  - `settings`（設定の永続化・既定値）
  - `copy` / `paste`（ホスト非依存ロジック）
- `clipboard`（Win32 クリップボード I/O）の初版（要実機検証）。
- パッケージ雛形（`package.ini`, `package.txt`, `aviutl2.toml`, 英語言語ファイル）。

### Added (フェーズ1 MVP)
- 汎用プラグインのエントリ／メニュー登録を実装（`lib.rs`）。右クリック「プラグイン」配下に
  「オブジェクトをクリップボードにコピー」「…から貼り付け」を追加。
- コピー: `call_read_section` で選択を収集 → 相対位置正規化 → JSON + テキストをクリップボードへ。
- 貼り付け: `call_edit_section`（単一 Undo）で個別配置。衝突は Skip（通知）。基準=現在フレーム＋現在レイヤー。
- `aviutl2 = git(e1306125)` を有効化（`aviutl2-eframe` 非依存＝egui/wgpu を引かない）。
- Rust 1.97.1 (MSVC) でビルド確認。`cargo test` 11 件 green。cdylib(`object_clipboard.dll`) リンク成功。

### Changed (ショートカット運用へ一本化)
- コピー／貼り付けを **編集メニュー（プラグイン配下）に登録**（`#[edit(...)]`）し、
  「設定 → ショートカットキーの設定」から割り当て可能にした。
- 実機確認: 標準コピー/貼り付けの割り当てを外し、`Ctrl+C` / `Ctrl+V` を本プラグインへ割り当て可能（S6 ✅）。
- **右クリック（オブジェクト／レイヤー）メニューは廃止**（利用者要望。ショートカット運用に一本化）。

### Fixed
- クリップボード読み出し時、`GlobalSize` が返す確保サイズに含まれる NUL 終端以降を切り落とすように修正
  （JSON パースが「trailing characters」で失敗していた不具合）。

### Verified (実機: AviUtl2 v2.1.4 系)
- コピー→貼り付けが動作。貼り付け位置=基準（現在フレーム＋選択レイヤー）に一致、内容一致。
- **別プロセスの AviUtl2 への貼り付けに成功**（本プラグインの主目的）。
- Ctrl+Z 1 回で貼り付け前へ復帰（T-25）。
- 右クリック「プラグイン」配下にメニュー表示（オブジェクト／レイヤー両メニュー）。
- S3 確定: `get_object_alias` は 0 始まりの単体 `[Object]` 形を返し、`create_object_from_alias` の
  layer/frame 引数で配置される（個別配置方式が正しく機能）。

### Notes
- 動作確認バージョン: 本体を beta32 → v2.1.4 系へ更新後にロード成功（beta32 では要求バージョン未満で拒否）。
