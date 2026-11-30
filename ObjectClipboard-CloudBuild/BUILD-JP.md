# ObjectClipboard のクラウドビルド手順（日本語）

このパッケージは、Windows のビルド環境を手元に用意せず GitHub Actions の Windows ランナーで `.aux2` をビルドするための設定を追加したものです。

## 重要
- このZIP自体にはコンパイル済み `.aux2` は含まれていません。
- GitHub Actions 上でビルドが成功した後、Actions の Artifacts からZIPを取得します。
- このリポジトリのコードが実際にAviUtl2上で動くか、複数選択オブジェクトの相対配置が維持されるかは、AviUtl2実機での検証が必要です。
- 元のREADMEにある通り、グループ化の保持は非対応です。

## 手順
1. GitHubにログインし、新しい空のリポジトリを作成します（Public/Privateどちらでも可）。
2. このZIPを展開し、中身をリポジトリのルートへアップロードしてコミットします。
3. GitHubリポジトリの **Actions** タブを開きます。
4. 左側の **Build AviUtl2 plugin (Windows x64)** を選び、**Run workflow** を実行します。
5. ビルドが緑色のチェックで完了したら、実行結果ページ下部の **Artifacts** から `ObjectClipboard-AviUtl2-Windows-x64` をダウンロードします。
6. ZIPを展開し、`plugin/object_clipboard/object_clipboard.aux2` を `%ProgramData%\aviutl2\Plugin\object_clipboard\` に配置します。
7. `Language/English.object_clipboard.aul2` を `%ProgramData%\aviutl2\Language\` に配置し、AviUtl2を再起動します。

## ビルド失敗時
Actionsの実行ログに表示される最初の `error:` または `error[E...]` の前後を保存してください。依存先 `aviutl2-rs` のAPI変更やGit依存関係の更新で失敗する可能性があります。
