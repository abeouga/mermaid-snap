//! ワークベンチ：リポジトリの .md にある図を 1 つずつ開き、
//! 編集した図のコードと PNG を、その .md と images/ に書き戻す。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};

use crate::embed;
use crate::markdown::{self, Block, MdFile};

/// リポジトリを指定しないときに、exe の隣と、exe のフォルダーの隣で探す名前（clone したままの名前も探す）。
const NEIGHBORS: [&str; 3] = ["kusakari_document", "kusakari-usecase", "kusakari-document"];

pub struct Repo {
    root: PathBuf,
}

/// 起動して、ワークベンチの画面を開く。
pub fn run(args: Vec<String>) {
    let Some(root) = choose_repo(args.first()) else { return };
    remember_repo(&root);
    tauri::Builder::default()
        .manage(Repo { root })
        .invoke_handler(tauri::generate_handler![list_pages, load_page, save_page])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "workbench", WebviewUrl::App("workbench.html".into()))
                .title("Mermaid Snap ワークベンチ")
                .inner_size(1440.0, 900.0)
                .min_inner_size(900.0, 600.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("ワークベンチを起動できませんでした");
}

// ---- リポジトリを決める ----

/// 引数 → exe のまわりの決まった名前 → 前に開いたフォルダー → フォルダーを選ぶ画面、の順に決める。
fn choose_repo(arg: Option<&String>) -> Option<PathBuf> {
    if let Some(a) = arg {
        let p = std::path::absolute(a).unwrap_or_else(|_| PathBuf::from(a));
        if p.is_dir() {
            return Some(p);
        }
        error_box(&format!("リポジトリのフォルダーが見つかりません：\n{}", p.display()));
        return None;
    }
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if let Some(dir) = &exe_dir {
        let bases = [Some(dir.clone()), dir.parent().map(Path::to_path_buf)];
        for base in bases.iter().flatten() {
            for name in NEIGHBORS {
                let p = base.join(name);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    if let Some(p) = last_repo_file().and_then(|f| fs::read_to_string(f).ok()).map(|s| PathBuf::from(s.trim())) {
        if p.is_dir() {
            return Some(p);
        }
    }
    rfd::FileDialog::new().set_title("図を直すリポジトリのフォルダーを選んでください").pick_folder()
}

fn last_repo_file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("io.github.abeouga.mermaidsnap").join("last-repo.txt"))
}

fn remember_repo(root: &Path) {
    if let Some(f) = last_repo_file() {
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

// ---- パス ----

fn to_posix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

impl Repo {
    fn rel(&self, abs: &Path) -> String {
        to_posix(abs.strip_prefix(&self.root).unwrap_or(abs))
    }

    /// リポジトリの中のパスだけを受け付ける。
    fn resolve(&self, rel: &str) -> Result<PathBuf, String> {
        let abs = std::path::absolute(self.root.join(rel)).map_err(|e| e.to_string())?;
        if abs == self.root || !abs.starts_with(&self.root) {
            return Err("リポジトリの外は扱えません".into());
        }
        Ok(abs)
    }

    fn md_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        collect_md(&self.root, &mut out);
        out
    }
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_md(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
            out.push(path);
        }
    }
}

fn branch(root: &Path) -> String {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(["branch", "--show-current"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// ページの ID は `<.md のパス>#<何番目の図か>`。
fn parse_id(id: &str) -> Result<(String, usize), String> {
    let bad = || "ページの ID が違います".to_string();
    let (file, n) = id.rsplit_once('#').ok_or_else(bad)?;
    let n: usize = n.parse().map_err(|_| bad())?;
    if file.is_empty() || n == 0 {
        return Err(bad());
    }
    Ok((file.to_string(), n))
}

// ---- 画面に返すもの ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSummary {
    id: String,
    file: String,
    index: usize,
    count: usize,
    heading: String,
    has_png: bool,
    linked: bool,
}

#[derive(Serialize)]
pub struct PageList {
    repo: String,
    branch: String,
    pages: Vec<PageSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageDetail {
    id: String,
    file: String,
    index: usize,
    count: usize,
    heading: String,
    hash: String,
    code: String,
    png: String,
    has_png: bool,
    linked: bool,
    layout: Option<Value>,
    theme: Option<String>,
    layout_stale: bool,
}

#[derive(Deserialize)]
pub struct SaveRequest {
    id: String,
    hash: String,
    code: String,
    png: String,
    theme: Option<String>,
    layout: Option<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    md_changed: bool,
    png: String,
    page: PageDetail,
}

// ---- 画面から呼ぶ命令 ----

#[tauri::command]
fn list_pages(repo: State<Repo>) -> PageList {
    let mut pages = Vec::new();
    for abs in repo.md_files() {
        let Ok(md) = markdown::read(&abs) else { continue };
        let list = markdown::blocks(&md.lines);
        let file = repo.rel(&abs);
        for (i, b) in list.iter().enumerate() {
            let png = markdown::png_place(&abs, b, i);
            pages.push(PageSummary {
                id: format!("{}#{}", file, i + 1),
                file: file.clone(),
                index: i + 1,
                count: list.len(),
                heading: b.heading.clone(),
                has_png: png.abs.exists(),
                linked: png.linked,
            });
        }
    }
    PageList { repo: repo.root.to_string_lossy().into_owned(), branch: branch(&repo.root), pages }
}

#[tauri::command]
fn load_page(repo: State<Repo>, id: String) -> Result<PageDetail, String> {
    page_detail(&repo, &id)
}

#[tauri::command]
fn save_page(repo: State<Repo>, req: SaveRequest) -> Result<SaveResult, String> {
    save(&repo, req)
}

fn open_block(repo: &Repo, id: &str) -> Result<(PathBuf, usize, MdFile, Vec<Block>), String> {
    let (file, index) = parse_id(id)?;
    let abs = repo.resolve(&file)?;
    if !abs.exists() {
        return Err(format!("ファイルがありません: {file}"));
    }
    let md = markdown::read(&abs).map_err(|e| e.to_string())?;
    let list = markdown::blocks(&md.lines);
    if index > list.len() {
        return Err(format!("図がありません: {id}"));
    }
    Ok((abs, index, md, list))
}

fn page_detail(repo: &Repo, id: &str) -> Result<PageDetail, String> {
    let (abs, index, md, list) = open_block(repo, id)?;
    let b = &list[index - 1];
    let png = markdown::png_place(&abs, b, index - 1);
    let has_png = png.abs.exists();
    let (mut layout, mut theme, mut png_code) = (None, None, None);
    if has_png {
        let texts = fs::read(&png.abs).map(|buf| embed::png_texts(&buf)).unwrap_or_default();
        png_code = texts.get(embed::SOURCE_KEY).cloned();
        if let Some(Ok(v)) = texts.get(embed::LAYOUT_KEY).map(|s| serde_json::from_str::<Value>(s)) {
            layout = v.get("layout").filter(|l| !l.is_null()).cloned();
            theme = v.get("theme").and_then(Value::as_str).map(String::from);
        }
    }
    // PNG に入っているコードが今のコードと同じときだけ、手直しを戻せる
    let same = png_code.as_deref().map(|c| c.trim() == b.code.trim());
    let layout_stale = layout.is_some() && same == Some(false);
    Ok(PageDetail {
        id: id.to_string(),
        file: repo.rel(&abs),
        index,
        count: list.len(),
        heading: b.heading.clone(),
        hash: md.hash,
        code: b.code.clone(),
        png: repo.rel(&png.abs),
        has_png,
        linked: png.linked,
        layout: if same == Some(true) { layout } else { None },
        theme,
        layout_stale,
    })
}

fn save(repo: &Repo, req: SaveRequest) -> Result<SaveResult, String> {
    let Some(b64) = req.png.strip_prefix("data:image/png;base64,") else {
        return Err("保存する中身が足りません".into());
    };
    let (abs, index, mut md, list) = open_block(repo, &req.id)?;
    if md.hash != req.hash {
        return Err("開いた後に .md が変わっています。読み込み直してから保存してください".into());
    }
    let b = &list[index - 1];
    let place = markdown::png_place(&abs, b, index - 1);
    repo.resolve(&repo.rel(&place.abs))?;

    let new_code = req.code.replace("\r\n", "\n").replace('\r', "\n");
    let new_code = new_code.trim_end_matches('\n');
    let mut changed = false;
    if !place.linked {
        // 画像の行が無ければ、閉じの行の後に足す
        let after = (b.end + 1).min(md.lines.len());
        let stem = abs.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut add = vec![String::new(), format!("![{} の図 {}](<{}>)", stem, index, place.rel)];
        if md.lines.get(after).is_some_and(|l| !l.trim().is_empty()) {
            add.push(String::new());
        }
        md.lines.splice(after..after, add);
        changed = true;
    }
    if new_code != b.code.trim_end_matches('\n') {
        let body: Vec<String> = new_code
            .split('\n')
            .map(|l| if l.is_empty() { String::new() } else { format!("{}{}", b.indent, l) })
            .collect();
        md.lines.splice(b.start + 1..b.end.min(md.lines.len()), body);
        changed = true;
    }

    let raw = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|_| "PNG が読めません".to_string())?;
    if !embed::is_png(&raw) {
        return Err("PNG ではありません".into());
    }
    let layout = serde_json::json!({
        "theme": req.theme.as_deref().unwrap_or("default"),
        "layout": req.layout.filter(|l| !l.is_null()).unwrap_or_else(|| serde_json::json!({})),
    });
    let source = format!("{new_code}\n");
    let layout = layout.to_string();
    let out = embed::png_embed(&raw, &[(embed::SOURCE_KEY, &source), (embed::LAYOUT_KEY, &layout)]);
    if let Some(dir) = place.abs.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&place.abs, out).map_err(|e| format!("PNG を書けません: {e}"))?;
    if changed {
        markdown::write(&abs, &md).map_err(|e| format!(".md を書けません: {e}"))?;
    }
    Ok(SaveResult { md_changed: changed, png: repo.rel(&place.abs), page: page_detail(repo, &req.id)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(name: &str, md: &str) -> Repo {
        let root = std::env::temp_dir().join(format!("mermaid-snap-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs").join("図.md"), md).unwrap();
        Repo { root: std::path::absolute(root).unwrap() }
    }

    fn png_data_url() -> String {
        let png: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0, 5,
            0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
    }

    #[test]
    fn 保存するとコードを書き換えて画像の行を足す() {
        let repo = temp_repo("save", "\u{feff}# 題\r\n```mermaid\r\nA-->B\r\n```\r\n本文\r\n");
        let page = page_detail(&repo, "docs/図.md#1").unwrap();
        assert!(!page.linked);
        let r = save(
            &repo,
            SaveRequest {
                id: page.id.clone(),
                hash: page.hash,
                code: "A-->C\n".into(),
                png: png_data_url(),
                theme: None,
                layout: Some(serde_json::json!({ "x": 1 })),
            },
        )
        .unwrap();
        assert!(r.md_changed);
        assert_eq!(r.png, "docs/images/図-1.png");
        let text = fs::read_to_string(repo.root.join("docs").join("図.md")).unwrap();
        assert_eq!(text, "\u{feff}# 題\r\n```mermaid\r\nA-->C\r\n```\r\n\r\n![図 の図 1](<images/図-1.png>)\r\n\r\n本文\r\n");
        // 次に開くと、PNG に入れた手直しが戻る
        let again = page_detail(&repo, "docs/図.md#1").unwrap();
        assert!(again.linked && again.has_png);
        assert_eq!(again.layout, Some(serde_json::json!({ "x": 1 })));
        let _ = fs::remove_dir_all(&repo.root);
    }

    #[test]
    fn 開いた後に変わった_md_には保存しない() {
        let repo = temp_repo("stale", "```mermaid\nA-->B\n```\n");
        let page = page_detail(&repo, "docs/図.md#1").unwrap();
        fs::write(repo.root.join("docs").join("図.md"), "```mermaid\nA-->Z\n```\n").unwrap();
        let err = save(
            &repo,
            SaveRequest { id: page.id, hash: page.hash, code: "A-->C".into(), png: png_data_url(), theme: None, layout: None },
        )
        .err()
        .unwrap();
        assert!(err.contains("変わっています"));
        let _ = fs::remove_dir_all(&repo.root);
    }

    #[test]
    fn リポジトリの外は扱わない() {
        let repo = temp_repo("outside", "");
        assert!(repo.resolve("../x.md").is_err());
        assert!(repo.resolve("docs/図.md").is_ok());
        let _ = fs::remove_dir_all(&repo.root);
    }
}
