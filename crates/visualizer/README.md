# Syndocal 3D 0.1.0

Syndocal用の独立した照明プレビューです。Rust と wgpu で描画し、Syndocal 本体を起動せずに使えます。プロジェクトの保存や機材への出力は行いません。

## 起動

- Windows x86-64 では ZIP 全体を展開し、`syndocal-3d.exe` を起動します。未署名のため SmartScreen が警告する場合があります。
- macOS 12 以降の Apple Silicon では ZIP を展開し、`Syndocal 3D.app` を開きます。アドホック署名のみで、Developer ID 署名と公証はありません。Gatekeeper が起動を制限する場合があります。
- Linux x86-64 ではアーカイブを展開し、ディレクトリ内で `./syndocal-3d` を実行します。Ubuntu 22.04 をビルド基準とし、GTK 3、ALSA、udev、対応 GPU ドライバーが必要です。
- 配布元の GitHub Release と SHA256SUMS.txt を確認してください。実行には Vulkan、DX12、Metal など wgpu が使えるグラフィックス環境が必要です。

起動時は24灯とデモ用のレーザー扇が動きます。B で夕景と暗いステージを切り替え、C で自動周回、Space でアニメーションの一時停止ができます。

## ショーを見る

1. O またはドラッグ＆ドロップで `.sdc` を開きます。ファイル上限は64 MiBです。
2. 同梱の `phase1-mini-show.sdc` は保存時には消灯しています。→ で White Hit を選び、S で保存値に戻ります。
3. Art-Net を受信するときは、送信側と同じショーのパッチを読み込み、A を押します。既定はローカルの `127.0.0.1:6454` です。送信先の変更は自動では行いません。
4. 別PCから受ける場合は、起動時に受信PCのLAN側IPv4を指定します。例として `syndocal-3d --artnet 192.168.1.20:6454` と起動し、送信先にそのアドレスを指定します。macOSの実行ファイルはアプリ内の `Contents/MacOS/syndocal-3d` です。ショーの読み込み後に A で受信を有効にします。
5. タイトルに受信中のユニバース数が出ます。最後のパケットから3秒経ったユニバースはDMX値をゼロにします。再度 A または S で受信を止めます。Space はライブ受信を停止しません。

| 操作 | 機能 |
| --- | --- |
| 左ドラッグ、ホイール | カメラ回転、ズーム |
| 1 / 2 / 3 / 4 | 全体、正面、真上、斜め |
| C / F11 / Esc | 自動周回、全画面切替、全画面解除 |
| B / L | 背景、レーザー表示の切替 |
| − / ＋ | ヘイズの強さ |
| O / D | ショーを開く、デモに戻る |
| ← / → / S | 前後の照明キュー、保存値 |
| A | Art-Net の受信切替 |

## プレビュー範囲

- `.sdc` v1/v2 の保存値、キューに直接保存された灯体値、または ArtDmx 入力のいずれかを表示します。キューは保存属性に直接のターゲット値を重ねる静止プレビューです。タイムライン、トラッキング、フェード、エフェクト、マスターの再生は本体側で行い、出力を Art-Net で受けてください。
- 既存の visualizer によるディマー、RGBW、パン、チルト、取付方向、ビーム角の近似を使います。灯体ごとに主光軸は1本です。レーザー判定は BeamType の Laser または灯体名・プロファイル名に含まれる Laser / レーザーです。デモ用の多線スキャンを実プロジェクトに追加することはありません。
- ステージ平面図の高さは推定です。映像出力は面として表示し、外部メッシュやメディアは開きません。発光部以外の灯体モデルは固定です。ゴボ、プリズム、物理測光、実機のスキャナー軌跡や遮光の完全再現は対象外です。レーザーの安全性や照射可否の判断には使用できません。
- 画素数と光線数の積が3億を超えると、広いビームがある場面では、そのビームと水面に映る光を縦横1/2解像度で合成します。レーザーの直射光、細いビーム、舞台モデルは等倍のままです。

## Build and check

From the Syndocal repository root, with the pinned Rust toolchain and desktop system libraries installed, run

```sh
cargo test --locked --release -p visualizer --features viewer
cargo build --locked --release -p visualizer --features viewer --bin syndocal-3d
target/release/syndocal-3d --smoke
target/release/syndocal-3d --city --size 1920x1080 --capture city.png
target/release/syndocal-3d --city --size 1920x1080 --bench 4
python3 crates/visualizer/package.py
```

The benchmark repeats the demo light instances with offsets. It times CPU update, command submission and GPU completion over 120 offscreen frames after 12 warm-up frames. It excludes presentation and disk writes. The instance multiplier increases beam load only. Live output and hardware timing require separate testing.
