//! 開いたフォルダーの中の .md にある Mermaid の図を一覧にし、1 つずつ開き、
//! 編集した図のコードと PNG を書き戻す。PNG の置き場所などは、フォルダーの設定（folder_config）で決める。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::embed;
use crate::folder_config::FolderConfig;
use crate::markdown::{self, Block, MdFile};

pub struct Folder {
    root: PathBuf,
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
#[serde(rename_all = "camelCase")]
pub struct PageList {
    /// 開いたフォルダーの場所と名前
    repo: String,
    name: String,
    /// git のブランチ（git のフォルダーでなければ空）
    branch: String,
    pages: Vec<PageSummary>,
    /// 最初に開く図から外すフォルダー（.mermaid-snap.json の skipFirst）
    skip_first: Vec<String>,
    /// .mermaid-snap.json が読めなかったときの知らせ
    config_error: Option<String>,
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

fn to_posix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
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

fn md_name(md_abs: &Path) -> String {
    md_abs.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Folder {
    /// フォルダーを開く。フォルダーでなければ断る。
    pub fn open(path: &Path) -> Result<Self, String> {
        let root = std::path::absolute(path).map_err(|e| e.to_string())?;
        if root.is_file() {
            return Err(format!("ファイルではなく、フォルダーを開いてください: {}", root.display()));
        }
        if !root.is_dir() {
            return Err(format!("フォルダーが見つかりません: {}", root.display()));
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> String {
        self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| to_posix(&self.root))
    }

    fn rel(&self, abs: &Path) -> String {
        to_posix(abs.strip_prefix(&self.root).unwrap_or(abs))
    }

    /// フォルダーの中のパスだけを受け付ける。
    fn resolve(&self, rel: &str) -> Result<PathBuf, String> {
        let abs = std::path::absolute(self.root.join(rel)).map_err(|e| e.to_string())?;
        if abs == self.root || !abs.starts_with(&self.root) {
            return Err("開いたフォルダーの外は扱えません".into());
        }
        Ok(abs)
    }

    fn branch(&self) -> String {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.root).args(["branch", "--show-current"]);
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

    /// 図の一覧。設定はそのたびに読み直す（.mermaid-snap.json を直したら「読み直す」で効く）。
    pub fn list(&self) -> PageList {
        let (config, config_error) = FolderConfig::load(&self.root);
        let mut files = Vec::new();
        collect_md(&self.root, &mut files);
        let mut pages = Vec::new();
        for abs in files {
            let Ok(md) = markdown::read(&abs) else { continue };
            let list = markdown::blocks(&md.lines);
            let file = self.rel(&abs);
            for (i, b) in list.iter().enumerate() {
                let png = markdown::png_place(&abs, b, &config.png_rel(&md_name(&abs), i + 1));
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
        PageList {
            repo: self.root.to_string_lossy().into_owned(),
            name: self.name(),
            branch: self.branch(),
            pages,
            skip_first: config.skip_first,
            config_error,
        }
    }

    fn open_block(&self, id: &str) -> Result<(PathBuf, usize, MdFile, Vec<Block>), String> {
        let (file, index) = parse_id(id)?;
        let abs = self.resolve(&file)?;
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

    pub fn detail(&self, id: &str) -> Result<PageDetail, String> {
        let (config, _) = FolderConfig::load(&self.root);
        let (abs, index, md, list) = self.open_block(id)?;
        let b = &list[index - 1];
        let png = markdown::png_place(&abs, b, &config.png_rel(&md_name(&abs), index));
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
            file: self.rel(&abs),
            index,
            count: list.len(),
            heading: b.heading.clone(),
            hash: md.hash,
            code: b.code.clone(),
            png: self.rel(&png.abs),
            has_png,
            linked: png.linked,
            layout: if same == Some(true) { layout } else { None },
            theme,
            layout_stale,
        })
    }

    pub fn save(&self, req: SaveRequest) -> Result<SaveResult, String> {
        let Some(b64) = req.png.strip_prefix("data:image/png;base64,") else {
            return Err("保存する中身が足りません".into());
        };
        let (config, _) = FolderConfig::load(&self.root);
        let (abs, index, mut md, list) = self.open_block(&req.id)?;
        if md.hash != req.hash {
            return Err("開いた後に .md が変わっています。読み込み直してから保存してください".into());
        }
        let b = &list[index - 1];
        let place = markdown::png_place(&abs, b, &config.png_rel(&md_name(&abs), index));
        self.resolve(&self.rel(&place.abs))?;

        let new_code = req.code.replace("\r\n", "\n").replace('\r', "\n");
        let new_code = new_code.trim_end_matches('\n');
        let mut changed = false;
        if !place.linked {
            // 画像の行が無ければ、閉じの行の後に足す
            let after = (b.end + 1).min(md.lines.len());
            let mut add = vec![String::new(), format!("![{} の図 {}](<{}>)", md_name(&abs), index, place.rel)];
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
        Ok(SaveResult { md_changed: changed, png: self.rel(&place.abs), page: self.detail(&req.id)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder_config::FILE_NAME;

    fn temp_folder(name: &str, md: &str) -> Folder {
        let root = std::env::temp_dir().join(format!("mermaid-snap-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs").join("図.md"), md).unwrap();
        Folder::open(&root).unwrap()
    }

    fn png_data_url() -> String {
        let png: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0, 5,
            0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
    }

    fn save_new(folder: &Folder, code: &str) -> SaveResult {
        let page = folder.detail("docs/図.md#1").unwrap();
        folder
            .save(SaveRequest {
                id: page.id,
                hash: page.hash,
                code: code.into(),
                png: png_data_url(),
                theme: None,
                layout: Some(serde_json::json!({ "x": 1 })),
            })
            .unwrap()
    }

    #[test]
    fn 保存するとコードを書き換えて画像の行を足す() {
        let folder = temp_folder("save", "\u{feff}# 題\r\n```mermaid\r\nA-->B\r\n```\r\n本文\r\n");
        assert!(!folder.detail("docs/図.md#1").unwrap().linked);
        let r = save_new(&folder, "A-->C\n");
        assert!(r.md_changed);
        assert_eq!(r.png, "docs/images/図-1.png");
        let text = fs::read_to_string(folder.root.join("docs").join("図.md")).unwrap();
        assert_eq!(text, "\u{feff}# 題\r\n```mermaid\r\nA-->C\r\n```\r\n\r\n![図 の図 1](<images/図-1.png>)\r\n\r\n本文\r\n");
        // 次に開くと、PNG に入れた手直しが戻る
        let again = folder.detail("docs/図.md#1").unwrap();
        assert!(again.linked && again.has_png);
        assert_eq!(again.layout, Some(serde_json::json!({ "x": 1 })));
        let _ = fs::remove_dir_all(&folder.root);
    }

    #[test]
    fn 設定の場所に_png_を作る() {
        let folder = temp_folder("config", "```mermaid\nA-->B\n```\n");
        fs::write(folder.root.join(FILE_NAME), r#"{ "png": "assets/{name}_{n}.png", "skipFirst": ["old"] }"#).unwrap();
        let list = folder.list();
        assert_eq!(list.skip_first, vec!["old".to_string()]);
        assert!(list.config_error.is_none());
        let r = save_new(&folder, "A-->B");
        assert_eq!(r.png, "docs/assets/図_1.png");
        let text = fs::read_to_string(folder.root.join("docs").join("図.md")).unwrap();
        assert!(text.contains("![図 の図 1](<assets/図_1.png>)"));
        let _ = fs::remove_dir_all(&folder.root);
    }

    #[test]
    fn 開いた後に変わった_md_には保存しない() {
        let folder = temp_folder("stale", "```mermaid\nA-->B\n```\n");
        let page = folder.detail("docs/図.md#1").unwrap();
        fs::write(folder.root.join("docs").join("図.md"), "```mermaid\nA-->Z\n```\n").unwrap();
        let err = folder
            .save(SaveRequest { id: page.id, hash: page.hash, code: "A-->C".into(), png: png_data_url(), theme: None, layout: None })
            .err()
            .unwrap();
        assert!(err.contains("変わっています"));
        let _ = fs::remove_dir_all(&folder.root);
    }

    #[test]
    fn フォルダーの外は扱わない() {
        let folder = temp_folder("outside", "");
        assert!(folder.resolve("../x.md").is_err());
        assert!(folder.resolve("docs/図.md").is_ok());
        assert!(Folder::open(&folder.root.join("ない")).is_err());
        let _ = fs::remove_dir_all(&folder.root);
    }
}
