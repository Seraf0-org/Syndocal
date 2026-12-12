# Syndocal 3D 0.2.0

Syndocal用の独立した照明プレビューです。Rust と wgpu で描画し、Syndocal 本体を起動せずに使えます。プロジェクトの保存や機材への出力は行いません。

## 起動

- Windows x86-64 では ZIP 全体を展開し、`syndocal-3d.exe` を起動します。未署名のため SmartScreen が警告する場合があります。
- macOS 12 以降の Apple Silicon では ZIP を展開し、`Syndocal 3D.app` を開きます。アドホック署名のみで、Developer ID 署名と公証はありません。Gatekeeper が起動を制限する場合があります。
- Linux x86-64 ではアーカイブを展開し、ディレクトリ内で `./syndocal-3d` を実行します。Ubuntu 22.04 をビルド基準とし、GTK 3、ALSA、udev、対応 GPU ドライバーが必要です。
- 配布元の GitHub Release と SHA256SUMS.txt を確認してください。実行には Vulkan、DX12、Metal など wgpu が使えるグラフィックス環境が必要です。

起動時は屋内のデモステージに36台が並びます。5・6 で灯体の接写に切り替えると、スポット、19眼ウォッシュ、レーザー、2灯ブラインダー、PAR、12眼LEDバーを順に確認できます。ドラッグで裏面や取付部を確認し、1 で舞台全体に戻ります。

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
| B / L | 作業灯、レーザー表示の切替 |
| 5 / 6 | 灯体の接写。デモは種類ごと、ショーはパッチ順 |
| G / P | GDTFの読み込み、ショーに保存された基本形状の使用 |
| Space | デモとカメラの一時停止 |
| − / ＋ | ヘイズの強さ |
| O / D | ショーを開く、デモに戻る |
| ← / → / S | 前後の照明キュー、保存値 |
| A | Art-Net の受信切替 |

## 灯体を合わせる

- 最初はプロファイル名、ラベル、ビーム種別などから汎用モデルを選びます。機種不明時はスポットを使います。汎用モデルは独自に造形した概形です。床置きと吊りは設置高さから推定します。接写では汎用モデルを正立させ、レンズを見やすい角度と明るさで表示します。
- プロジェクトを開いた後、G またはドラッグ＆ドロップで手元の `.gdtf` を指定できます。メーカーと機種名、記載があればDMXモードが一致した灯体に、アーカイブ内のGLB、3DS、OBJ、基本形状を適用します。材質は共通です。Pan と Tilt の制御先が親子の Axis として特定できる場合は、軸の支点からヨークとヘッドを回します。特定できない場合は形状を固定し、光軸を更新します。複数の機種は順に読み込めます。
- アーカイブは64 MiB、個々のメッシュは8 MiBまでです。未対応形式、欠落、過大なデータはエラーとして元の表示を維持します。プロジェクト中の外部パスは自動で開きません。設定は保存せず、ショーを開き直すと汎用モデルに戻ります。P は読み込み直後に使えます。
- デモの光軸と灯体は視覚確認用です。個別機種の配光測定、照度計算、レーザーの安全性や照射可否の判断には使えません。

## プレビュー範囲

- `.sdc` v1/v2 の保存値、キューに直接保存された灯体値、または ArtDmx 入力のいずれかを表示します。キューは保存属性に直接のターゲット値を重ねる静止プレビューです。タイムライン、トラッキング、フェード、エフェクト、マスターの再生は本体側で行い、出力を Art-Net で受けてください。
- ディマー、RGBW、パン、チルト、取付方向、ビーム角を既存の visualizer で近似します。プロジェクトの主光軸は1台につき1方向で、汎用バーとブラインダーでは複数のレンズに分けて投射します。デモの多線レーザー走査は実プロジェクトには追加しません。
- ステージ平面図の高さは推定です。映像は面として表示します。ゴボ、プリズム、個別ピクセル制御、実機の走査軌跡、全遮蔽物の影は再現していません。
- 画素数と光線数の積が3億を超える場合は広いビームを縦横1/2解像度で合成し、極端に広い光の反射を省きます。細い光やレーザー、舞台モデルは等倍です。

## Build and check

From the Syndocal repository root, with the pinned Rust toolchain and desktop system libraries installed, run

```sh
cargo test --locked --release -p visualizer --features viewer
cargo build --locked --release -p visualizer --features viewer --bin syndocal-3d
target/release/syndocal-3d --smoke
target/release/syndocal-3d --size 1920x1080 --capture stage.png
target/release/syndocal-3d --fixture 9 --yaw 45 --size 1280x960 --capture wash.png
target/release/syndocal-3d --size 1920x1080 --bench 1
python3 crates/visualizer/package.py
```

The benchmark repeats the demo light instances with offsets. It times CPU update, command submission and GPU completion over 120 offscreen frames after 12 warm-up frames. It excludes presentation and disk writes. The instance multiplier increases beam load only. Live output and hardware timing require separate testing.
