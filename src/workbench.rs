//! ワークベンチのアプリ：ウィンドウを開き、画面から呼ぶ命令を受け持つ。
//! 図の一覧・読み書きは folder、PNG の置き場所などの決まりは folder_config。
//!
//! 開くフォルダーは、起動の引数 → 前に開いたフォルダー → 開いていない、の順に決める。
//! 開いていないときは、画面の「フォルダーを開く」かドラッグ＆ドロップで開く。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine;
use tauri::{State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::folder::{Folder, PageDetail, PageList, SaveRequest, SaveResult};

const TITLE: &str = "Mermaid Snap ワークベンチ";

/// 開いているフォルダー。画面から切り替えるので Mutex に入れる。
pub struct Opened(Mutex<Option<Folder>>);

impl Opened {
    fn with<T>(&self, f: impl FnOnce(&Folder) -> Result<T, String>) -> Result<T, String> {
        let guard = self.0.lock().map_err(|_| "開いているフォルダーを読めません".to_string())?;
        let folder = guard.as_ref().ok_or_else(|| "フォルダーを開いていません".to_string())?;
        f(folder)
    }
}

/// 起動して、ワークベンチを開く。
pub fn run(args: Vec<String>) {
    let folder = match args.first() {
        Some(arg) => match Folder::open(Path::new(arg)) {
            Ok(f) => Some(f),
            Err(e) => {
                error_box(&e);
                return;
            }
        },
        None => last_folder().and_then(|p| Folder::open(&p).ok()),
    };
    if let Some(f) = &folder {
        remember_folder(f.root());
    }
    let title = window_title(folder.as_ref());
    tauri::Builder::default()
        .manage(Opened(Mutex::new(folder)))
        .invoke_handler(tauri::generate_handler![list_pages, open_folder, choose_folder, load_page, save_page, save_file])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "workbench", WebviewUrl::App("index.html".into()))
                .title(title)
                .inner_size(1440.0, 900.0)
                .min_inner_size(900.0, 600.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("ワークベンチを起動できませんでした");
}

fn window_title(folder: Option<&Folder>) -> String {
    match folder {
        Some(f) => format!("{} — {TITLE}", f.name()),
        None => TITLE.to_string(),
    }
}

// ---- 前に開いたフォルダー ----

fn last_folder_file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("io.github.abeouga.mermaidsnap").join("last-repo.txt"))
}

fn last_folder() -> Option<PathBuf> {
    let text = fs::read_to_string(last_folder_file()?).ok()?;
    Some(PathBuf::from(text.trim()))
}

fn remember_folder(root: &Path) {
    if let Some(f) = last_folder_file() {
        if let Some(dir) = f.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(f, root.to_string_lossy().as_bytes());
    }
}

fn error_box(text: &str) {
    rfd::MessageDialog::new()
        .set_title("Mermaid Snap")
        .set_description(text)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

/// フォルダーに切り替えて、その一覧を返す。
fn switch_to(window: &WebviewWindow, opened: &Opened, path: &Path) -> Result<PageList, String> {
    let folder = Folder::open(path)?;
    let list = folder.list();
    remember_folder(folder.root());
    let _ = window.set_title(&window_title(Some(&folder)));
    *opened.0.lock().map_err(|_| "開いているフォルダーを書き換えられません".to_string())? = Some(folder);
    Ok(list)
}

// ---- 画面から呼ぶ命令 ----

/// 開いているフォルダーの図の一覧。開いていなければ None。
#[tauri::command]
fn list_pages(opened: State<Opened>) -> Result<Option<PageList>, String> {
    let guard = opened.0.lock().map_err(|_| "開いているフォルダーを読めません".to_string())?;
    Ok(guard.as_ref().map(Folder::list))
}

/// ドラッグ＆ドロップしたフォルダーを開く。
#[tauri::command]
fn open_folder(window: WebviewWindow, opened: State<Opened>, path: String) -> Result<PageList, String> {
    switch_to(&window, &opened, Path::new(&path))
}

/// 「フォルダーを開く」：フォルダーを選ぶ画面を出して開く。やめたら None。
#[tauri::command(async)]
fn choose_folder(window: WebviewWindow, opened: State<'_, Opened>) -> Result<Option<PageList>, String> {
    let start = opened.0.lock().ok().and_then(|g| g.as_ref().map(|f| f.root().to_path_buf()));
    let mut dialog = rfd::FileDialog::new().set_parent(&window).set_title("図のある .md を探すフォルダーを選んでください");
    if let Some(dir) = start.as_deref().and_then(Path::parent) {
        dialog = dialog.set_directory(dir);
    }
    match dialog.pick_folder() {
        Some(path) => switch_to(&window, &opened, &path).map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
fn load_page(opened: State<Opened>, id: String) -> Result<PageDetail, String> {
    opened.with(|f| f.detail(&id))
}

#[tauri::command]
fn save_page(opened: State<Opened>, req: SaveRequest) -> Result<SaveResult, String> {
    opened.with(|f| f.save(req))
}

/// 「PNG保存」「SVG保存」：保存先を選ぶ画面を出して書く。やめたら false。
#[tauri::command(async)]
fn save_file(window: WebviewWindow, name: String, data: String) -> Result<bool, String> {
    let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(path) = rfd::FileDialog::new()
        .set_parent(&window)
        .set_file_name(&name)
        .add_filter(ext.to_uppercase(), &[ext.as_str()])
        .save_file()
    else {
        return Ok(false);
    };
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "保存する中身が読めません".to_string())?;
    fs::write(&path, bytes).map_err(|e| format!("書けません: {} ({e})", path.display()))?;
    Ok(true)
}
