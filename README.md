# Mermaid Snap ワークベンチの手順書

kusakari-document（GitHub の abeouga/kusakari-usecase）の `.md` にある Mermaid の図を、1 つずつ開いて直し、「保存して次へ」で図のコードと PNG を書き戻す道具です。

## 別の PC で動かすまで

### 1. exe を落とす

GitHub の abeouga/mermaid-snap の Releases から `MermaidSnap.exe` を落とします。
Node.js などを入れる必要はありません（画面は Windows に入っている WebView2 で描きます）。

### 2. 図のリポジトリを clone し、exe を隣に置く

```
（どこでもよいフォルダー。たとえばデスクトップ）
├─ MermaidSnap.exe
└─ kusakari-usecase    ← git clone https://github.com/abeouga/kusakari-usecase.git
```

- 図のリポジトリのフォルダー名は `kusakari-usecase`（clone したままの名前）、`kusakari_document`、`kusakari-document` のどれでも見つけます。
- exe と同じフォルダーか、exe のフォルダーの 1 つ上にあれば見つけます。

### 3. 起動する

**`MermaidSnap.exe` をダブルクリック**すると、ワークベンチのウィンドウが開きます。

- リポジトリが隣に無いときは、フォルダーを選ぶ画面が出ます。選んだフォルダーは覚えておき、次からはそれを開きます。
- 別のリポジトリを開くときは、そのフォルダーを `MermaidSnap.exe` の上にドラッグ＆ドロップします。

## 使い方

1. 左の一覧で図を選ぶ（フォルダー → ファイル → 図。図が 1 つだけのファイルは、ファイル名を押すとその図が開く）。上の検索欄で、ファイル名・見出しで絞り込めます。
2. 右で直す。
   - コード欄でコードを書き換える。コード欄は最初は閉じているので、左の「▶ コード」で開く。
   - 図の文字をダブルクリックして書き換える。クリックで選んで Backspace／Delete で消す（Ctrl+Z で戻す）。note は、文字か枠をクリックして Backspace／Delete で丸ごと消せる。シーケンス図の矢印をクリックすると、その矢印の文字を書ける（文字を全部消した矢印にも書ける）。
   - 「線を描く」で線を手で引く。表や線のラベルをドラッグで動かす。文字を選んで「中央ぞろえ」。
3. **「保存して次へ」（Ctrl+Enter）** を押す。次のことをしてから、次の図を開きます。
   - コードを変えていれば、`.md` のその図の中だけを書き換える。
   - 図の PNG を書き出して、`.md` の図の下の画像（`images/<ファイル名>-<番号>.png`）を置き換える。画像がまだ無ければ作って、`.md` に画像の行を足す。
4. 終わったら、リポジトリで変更を確かめて、自分で commit・push します（ワークベンチは commit しません）。

Ctrl+Z で 1 つ戻し、Ctrl+Y でやり直します。線や表の移動も、図の上での文字の書き換え・削除も、同じ順番で戻ります（コード欄に直接打ち込んだ分は、コード欄の中で Ctrl+Z）。

ほかのボタン：「保存」（Ctrl+S）、「前へ」（Ctrl+Shift+Enter）、「保存せず次へ」、「↻ 読み直す」（pull やブランチの切り替えの後に押す）、一覧の「◀ 折りたたむ」。

## 気をつけること

- **手で直した線や位置は、コードを変えると消えます。** 先にコードを直して保存し、そのあと線や位置を直して、もう一度保存します。
- 手で直した線や位置は、保存した PNG の中に入れてあります。別の PC で開いても、PNG があれば戻ります。
- ワークベンチを開いた後に、pull やブランチの切り替えで `.md` が変わると、上書きしないよう保存を断ります。「↻ 読み直す」を押してから直してください。
- ワークベンチは、この PC の中（127.0.0.1）からしか開けません。ほかの PC やスマートフォンからは開けません。

## 困ったとき

| 出たもの | すること |
| --- | --- |
| `リポジトリのフォルダーが見つかりません` | ドラッグ＆ドロップしたものがフォルダーか確かめる |
| ウィンドウが真っ白のまま | WebView2 が入っていない古い Windows です。Microsoft の「WebView2 Runtime」を入れる |
| 図の文字が PC の字体になる | ネットにつながっていないと、日本語のフォント（Noto Sans JP）を読めません。図はそのまま使えます |

## コマンドで図を書き出す

同じ exe に `snap` を付けると、Mermaid のコードを PNG・SVG にします（`MermaidSnap.exe snap --help`）。

```powershell
.MermaidSnap.exe snap 構成図.png 構成図.mmd
```

## 自分でビルドする

Rust（rustup の stable）を入れ、このリポジトリで次を実行すると、`targeteleasemermaid-snap.exe` ができます。
`v` で始まるタグを push すると、GitHub Actions がビルドして Releases に `MermaidSnap.exe` を置きます。

```powershell
cargo build --release
```

## フォルダーの中身

| ファイル | 役割 |
| --- | --- |
| `src/` | アプリの Rust の部分。`workbench.rs`（`.md` と PNG の読み書き）、`snap.rs`（コマンドでの書き出し）、`markdown.rs`（`.md` の中の図の取り出し）、`embed.rs`（画像へのコードの埋め込み） |
| `ui/workbench.html` | ワークベンチの画面（左に図の一覧、右に編集画面） |
| `ui/mermaid-snap.html` | 図の編集画面。単体でブラウザーで開いても使える（PNG のコピー・保存） |
| `ui/mermaid.min.js` | Mermaid 本体（11.4.1） |
| `tauri.conf.json`・`capabilities/`・`icons/`・`app.manifest` | アプリの設定（Tauri） |
| `CLAUDE.md` | Claude 向けの詳しい説明 |
| `THIRD_PARTY_NOTICES.md` | 同梱している Mermaid のライセンス（MIT License） |
