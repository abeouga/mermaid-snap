//! CLI：Mermaid のコードを、エディターと同じ見た目の SVG・PNG に書き出す。
//! exe の中の見えないウィンドウ（WebView2）で mermaid-snap.html を開いて描く。

use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::embed;

const THEMES: [&str; 4] = ["default", "neutral", "forest", "base"];
const TIMEOUT: Duration = Duration::from_secs(90);

const HELP: &str = "Mermaid Snap CLI — Mermaid のコードを白背景の SVG / PNG にする

使い方:
  mermaid-snap snap <出力ファイル> [入力ファイル] [オプション]
  mermaid-snap snap --extract <図ファイル>

  出力ファイル   拡張子で形式が決まる（.svg / .png）
  入力ファイル   Mermaid のコード（.mmd / .md / .txt）。省略すると標準入力から読む
                 .md の中の ```mermaid ～ ``` はそこだけを使う
                 このツールで作った .svg / .png を渡すと、中に埋め込んだコードを使う

オプション:
  --theme <名前>    default（既定） / neutral（白黒） / forest / base
  --scale <倍率>    PNG の画質。既定は 2
  --transparent     背景を透明にする（既定は白）
  --extract <図>    図に埋め込んだ Mermaid のコードを標準出力に出す
  --help            この説明を出す

書き出した図には、元の Mermaid のコードが埋め込まれる。
あとで直すときは --extract でコードを取り出し、直して同じ名前で書き出し直す。

例:
  mermaid-snap snap docs/images/構成図.svg 構成図.mmd
  mermaid-snap snap docs/images/構成図.png docs/images/構成図.svg --scale 3
  mermaid-snap snap --extract docs/images/構成図.svg

終了コード: 0 成功 / 1 Mermaid の書き間違い（内容は標準エラーに出る） / 2 その他のエラー";

fn fail(msg: &str, code: i32) -> ! {
    let mut err = std::io::stderr();
    let _ = writeln!(err, "{}", msg.trim_end());
    let _ = err.flush();
    process::exit(code);
}

/// 画面（mermaid-snap.html）に渡す仕事。
#[derive(Serialize, Clone)]
pub struct Job {
    code: String,
    theme: String,
    scale: f64,
    transparent: bool,
    png: bool,
}

/// 画面から返ってくる結果。
#[derive(Deserialize)]
pub struct JobResult {
    ok: bool,
    error: Option<String>,
    svg: Option<String>,
    png: Option<String>,
    code: Option<String>,
}

struct Task {
    job: Job,
    out: PathBuf,
    done: Mutex<bool>,
}

pub fn run(args: Vec<String>) {
    let mut theme = "default".to_string();
    let mut scale = 2.0f64;
    let mut transparent = false;
    let mut extract: Option<String> = None;
    let mut pos = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                return;
            }
            "--theme" => theme = it.next().unwrap_or_default(),
            "--scale" => scale = it.next().and_then(|s| s.parse().ok()).unwrap_or(f64::NAN),
            "--transparent" => transparent = true,
            "--extract" => extract = it.next(),
            s if s.starts_with("--") => fail(&format!("知らないオプションです: {s}\n使い方は mermaid-snap snap --help"), 2),
            _ => pos.push(a),
        }
    }

    if let Some(file) = extract {
        let path = Path::new(&file);
        if !path.exists() {
            fail(&format!("ファイルがありません: {file}"), 2);
        }
        match code_from_image(path) {
            None => fail("--extract に渡せるのは .svg か .png です", 2),
            Some(None) => fail("この図には Mermaid のコードが埋め込まれていません（このツール以外で作った図です）", 2),
            Some(Some(code)) => {
                let mut out = std::io::stdout();
                let _ = write!(out, "{}", if code.ends_with('\n') { code } else { code + "\n" });
                let _ = out.flush();
                return;
            }
        }
    }

    if pos.is_empty() {
        fail("出力ファイルを指定してください。\n使い方は mermaid-snap snap --help", 2);
    }
    if pos.len() > 2 {
        fail("引数が多すぎます。ファイル名に空白があるときは \" \" で囲んでください。", 2);
    }
    let out = std::path::absolute(&pos[0]).unwrap_or_else(|_| PathBuf::from(&pos[0]));
    let fmt = out.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if fmt != "svg" && fmt != "png" {
        fail("出力ファイルの拡張子は .svg か .png にしてください", 2);
    }
    if !THEMES.contains(&theme.as_str()) {
        fail(&format!("--theme は {} のどれかです", THEMES.join(" / ")), 2);
    }
    if !(scale > 0.0 && scale <= 8.0) {
        fail("--scale は 0 より大きく 8 以下の数にしてください", 2);
    }

    let code = match pos.get(1) {
        Some(input) => {
            let path = Path::new(input);
            if !path.exists() {
                fail(&format!("入力ファイルがありません: {input}"), 2);
            }
            match code_from_image(path) {
                Some(None) => fail("この図には Mermaid のコードが埋め込まれていません", 2),
                Some(Some(c)) => c,
                None => fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|e| fail(&e.to_string(), 2)),
            }
        }
        None => {
            let stdin = std::io::stdin();
            if stdin.is_terminal() {
                fail("入力ファイルを指定するか、標準入力でコードを渡してください。\n使い方は mermaid-snap snap --help", 2);
            }
            let mut s = String::new();
            let _ = stdin.lock().read_to_string(&mut s);
            s
        }
    };
    let code = code.trim_start_matches('\u{feff}').to_string();
    if code.trim().is_empty() {
        fail("Mermaid のコードが空です", 2);
    }

    let task = Task { job: Job { code, theme, scale, transparent, png: fmt == "png" }, out, done: Mutex::new(false) };
    render(task);
}

/// 画像ならその中のコード（無ければ Some(None)）、画像でなければ None。
fn code_from_image(path: &Path) -> Option<Option<String>> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let buf = fs::read(path).unwrap_or_else(|e| fail(&format!("読めません: {} ({e})", path.display()), 2));
    match ext.as_str() {
        "svg" => Some(embed::svg_extract(&String::from_utf8_lossy(&buf))),
        "png" => Some(embed::png_texts(&buf).remove(embed::SOURCE_KEY)),
        _ => None,
    }
}

fn render(task: Task) {
    thread::spawn(|| {
        thread::sleep(TIMEOUT);
        fail("図の書き出しが時間内に終わりませんでした", 2);
    });
    // 開いているワークベンチと、WebView2 のデータのフォルダーを分ける
    let data_dir = std::env::temp_dir().join("mermaid-snap-cli");
    tauri::Builder::default()
        .manage(task)
        .invoke_handler(tauri::generate_handler![snap_job, snap_done])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "snap", WebviewUrl::App("mermaid-snap.html#job".into()))
                .title("Mermaid Snap")
                .inner_size(1200.0, 900.0)
                .visible(false)
                .skip_taskbar(true)
                .data_directory(data_dir)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| fail(&format!("描く画面を起動できませんでした: {e}"), 2));
}

#[tauri::command]
fn snap_job(task: State<Task>) -> Job {
    task.job.clone()
}

#[tauri::command]
fn snap_done(app: AppHandle, task: State<Task>, result: JobResult) {
    let mut done = task.done.lock().unwrap_or_else(|e| e.into_inner());
    if *done {
        return;
    }
    *done = true;
    let code = match write_result(&task, result) {
        Ok(path) => {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "書き出しました: {}", path.display());
            let _ = out.flush();
            0
        }
        Err((msg, code)) => {
            let mut err = std::io::stderr();
            let _ = writeln!(err, "{}", msg.trim_end());
            let _ = err.flush();
            code
        }
    };
    // ウィンドウを閉じてから終える（閉じずに終えると、WebView2 が余計なエラーを出す）
    if let Some(w) = app.get_webview_window("snap") {
        let _ = w.destroy();
    }
    app.exit(code);
}

fn write_result(task: &Task, result: JobResult) -> Result<PathBuf, (String, i32)> {
    if !result.ok {
        return Err((format!("Mermaid の書き間違いがあります:\n{}", result.error.unwrap_or_default()), 1));
    }
    let code = result.code.unwrap_or_default();
    if let Some(dir) = task.out.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let bytes = if task.job.png {
        let data = result.png.unwrap_or_default();
        let b64 = data.split_once(',').map(|(_, b)| b).unwrap_or("");
        let raw = base64::engine::general_purpose::STANDARD.decode(b64).unwrap_or_default();
        if !embed::is_png(&raw) {
            return Err(("PNG を作れませんでした".into(), 2));
        }
        embed::png_embed(&raw, &[(embed::SOURCE_KEY, &code)])
    } else {
        embed::svg_embed(&result.svg.unwrap_or_default(), &code).into_bytes()
    };
    fs::write(&task.out, bytes).map_err(|e| (format!("書き出せません: {} ({e})", task.out.display()), 2))?;
    Ok(task.out.clone())
}
