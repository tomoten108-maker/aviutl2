# ObjectClipboard

![license](https://img.shields.io/badge/license-MIT-blue)
![AviUtl2](https://img.shields.io/badge/AviUtl2-v2.1.4%2B-green)
![built with Rust](https://img.shields.io/badge/built%20with-Rust-orange)

**AviUtl2 (AviUtl ExEdit2) のタイムライン上のオブジェクトを、Windows クリップボード経由でコピー＆ペーストできるようにする汎用プラグインです。**

AviUtl2 は標準ではオブジェクトのコピペをプロセス内バッファで完結させているため、
**AviUtl2 を 2 つ以上起動していると、片方のオブジェクトをもう片方へ直接コピペできません。**
ObjectClipboard はこれを **Ctrl+C / Ctrl+V 相当の 1 アクション**で行えるようにします
（同一プロセス・同一シーン内でも標準機能の上位互換として動作します）。

| 従来の回避策 | 問題点 |
|---|---|
| エイリアス(.object)を保存して読み込む | 名前付け・保存・呼び出しの 3 手間 |
| シーンをファイル保存 → シーンから作成 | シーン単位でしか扱えない |
| プロジェクトを D&D | シーンとして取り込まれる |

## 特徴

- 選択オブジェクトを **別プロセスの AviUtl2 のタイムラインへ貼り付け**（本命）
- 同一プロセス・同一シーン内でも動作（標準コピペの上位互換）
- 貼り付けは単一操作なので **Ctrl+Z 一回で元に戻せる**
- コピー元プロセスを閉じても、クリップボードに残っていれば貼り付け可能
- 好みのショートカットキーを割り当て可能（標準の Ctrl+C / Ctrl+V に割り当て直すことも可能）

## 動作環境

- **AviUtl2 v2.1.4 以上**（古い本体はロードを拒否します。例: 2.00beta32 は非対応）
- Windows 11 / 10 (x64)

## インストール

1. [Releases](../../releases) から最新の zip を入手して展開します。
2. 以下のように配置します（フォルダが無ければ作成）:
   - `object_clipboard.aux2` → `C:\ProgramData\aviutl2\Plugin\object_clipboard\object_clipboard.aux2`
   - `English.object_clipboard.aul2` → `C:\ProgramData\aviutl2\Language\English.object_clipboard.aul2`
3. AviUtl2 を再起動します。

> パッケージ (`.au2pkg.zip`) 形式での D&D インストール対応は今後追加予定です。

## 使い方

**編集メニュー「プラグイン」配下**に以下が追加されます。

- オブジェクトをクリップボードにコピー
- オブジェクトをクリップボードから貼り付け

貼り付けは現在フレーム＋選択レイヤーを基準に配置されます。主にショートカットキーで操作する運用を想定しています。

### ショートカットキーの割り当て

**設定 → ショートカットキーの設定**から、上記コマンドに任意のキーを割り当てられます
（プラグインは既定キーを設定できない仕様のため、割り当ては利用者が行います）。

- **無競合で使いたい場合（推奨）**: `Ctrl+Shift+C` / `Ctrl+Shift+V` を割り当て（標準のコピペはそのまま）
- **`Ctrl+C` / `Ctrl+V` で使いたい場合**: 設定画面で標準のコピー/貼り付けの割り当てを**先に外し**、
  本プラグインのコピー/貼り付けへ `Ctrl+C` / `Ctrl+V` を割り当てます（本プラグインは上位互換なので置き換え可能）。

## 既知の制約

- 同一 PC 上の別プロセス間が対象です。メディアは絶対パス参照のため、別 PC への持ち出しには使えません。
- シーンを参照するオブジェクトは、貼り付け先に同じシーンが無いと正しく再現できません。
- 貼り付け先に導入されていないスクリプト／プラグインを使うオブジェクトは再現できません。
- オブジェクトのグループ化は、AviUtl2 側に専用 API が無いため保持しません（エイリアスに内包される範囲まで）。

（シーン参照・未導入スクリプト・バージョン不一致などの**警告表示は今後追加予定**です。）

## ロードマップ

- [x] 単一オブジェクトのコピー／貼り付け（プロセス間）
- [x] ショートカットキー割り当て対応
- [ ] 複数オブジェクトの相対位置保持コピペの実機検証
- [ ] 切り取り（コピー＋元削除）
- [ ] 衝突戦略（スキップ／下方向へずらす／中止）
- [ ] 貼り付け基準位置の選択・設定ダイアログ
- [ ] 各種警告表示 / テキスト形式互換ペースト
- [ ] `.au2pkg.zip` パッケージ配布

## ビルド（開発者向け）

Rust (MSVC) + [`aviutl2-rs`](https://github.com/sevenc-nanashi/aviutl2-rs) で実装しています。

```bash
# ホスト非依存の純粋ロジックのユニットテスト
cargo test

# リリースビルド（成果物: target/release/object_clipboard.dll）
cargo build --release
```

ビルドした `object_clipboard.dll` を `object_clipboard.aux2` にリネームして配置します。
AviUtl2 SDK（`plugin2.h` 等）は本リポジトリには含めていません。公式配布物を別途入手してください。
API 調査の記録は [docs/spike-findings.md](docs/spike-findings.md) にあります。

## クレジット

- [`aviutl2-rs`](https://github.com/sevenc-nanashi/aviutl2-rs) — AviUtl2 SDK の Rust ラッパー
- AviUtl2 (AviUtl ExEdit2) — KENくん

## ライセンス

[MIT](LICENSE)
