//! .md の読み書きと、その中の ```mermaid の図の取り出し。

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

/// 改行コードと BOM を覚えておき、書き戻すときに元のとおりにする。
pub struct MdFile {
    pub hash: String,
    pub bom: bool,
    pub eol: &'static str,
    pub lines: Vec<String>,
}

/// 図のすぐ後にある画像の行（`![...](...)`）。
pub struct ImageLine {
    pub path: String,
}

/// 1 つの ```mermaid の図。start は開きの行、end は閉じの行（無ければ最後の行の次）。
pub struct Block {
    pub start: usize,
    pub end: usize,
    pub indent: String,
    pub code: String,
    pub heading: String,
    pub img: Option<ImageLine>,
}

/// 図の PNG の場所。linked は、.md の中に画像の行がもうあるか。
pub struct PngPlace {
    pub abs: PathBuf,
    pub linked: bool,
    /// 画像の行が無いときに足す、.md から見た場所。
    pub rel: String,
}

pub fn read(abs: &Path) -> std::io::Result<MdFile> {
    let buf = fs::read(abs)?;
    let mut h = DefaultHasher::new();
    h.write(&buf);
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    let bom = text.starts_with('\u{feff}');
    if bom {
        text.remove(0);
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    Ok(MdFile { hash: format!("{:016x}", h.finish()), bom, eol, lines })
}

pub fn write(abs: &Path, md: &MdFile) -> std::io::Result<()> {
    let mut out = String::new();
    if md.bom {
        out.push('\u{feff}');
    }
    out.push_str(&md.lines.join(md.eol));
    fs::write(abs, out)
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("正しい正規表現"))
}

fn heading_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^#{1,6}\s+(.*)$")
}

fn open_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^(\s*)(`{3,}|~{3,})\s*mermaid\b")
}

fn fence_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^\s*(`{3,}|~{3,})")
}

fn image_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^\s*!\[([^\]]*)\]\((?:<([^>]+)>|([^)\s]+))\)\s*$")
}

/// 開きのフェンスと同じ文字で、同じ数以上並んだ行が閉じになる。
fn close_re(fence: &str) -> Regex {
    let ch = if fence.starts_with('`') { "`" } else { "~" };
    Regex::new(&format!(r"^\s*{}{{{},}}\s*$", ch, fence.len())).expect("正しい正規表現")
}

fn find_close(lines: &[String], from: usize, close: &Regex) -> usize {
    let mut j = from;
    while j < lines.len() && !close.is_match(&lines[j]) {
        j += 1;
    }
    j
}

/// ```mermaid の図を、.md の中の順に取り出す。ほかの言語のコードブロックの中は見ない。
pub fn blocks(lines: &[String]) -> Vec<Block> {
    let mut list = Vec::new();
    let mut heading = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if let Some(h) = heading_re().captures(line) {
            heading = h[1].trim().to_string();
            i += 1;
            continue;
        }
        let Some(open) = open_re().captures(line) else {
            if let Some(f) = fence_re().captures(line) {
                i = find_close(lines, i + 1, &close_re(&f[1]));
            }
            i += 1;
            continue;
        };
        let indent = open[1].to_string();
        let end = find_close(lines, i + 1, &close_re(&open[2]));
        let code = lines[i + 1..end]
            .iter()
            .map(|l| l.strip_prefix(indent.as_str()).unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n");
        // 閉じの後、空行を飛ばした最初の行が画像なら、それをこの図の PNG とする
        let mut k = end + 1;
        while k < lines.len() && lines[k].trim().is_empty() {
            k += 1;
        }
        let img = lines.get(k).and_then(|l| image_re().captures(l)).map(|m| ImageLine {
            path: m.get(2).or_else(|| m.get(3)).map(|x| x.as_str().to_string()).unwrap_or_default(),
        });
        list.push(Block { start: i, end, indent, code, heading: heading.clone(), img });
        i = end + 1;
    }
    list
}

/// 図の PNG の場所を決める。画像の行がその図の PNG を指していればそこ、
/// 無ければ `<.md のフォルダー>/images/<.md の名前>-<番号>.png`。
pub fn png_place(md_abs: &Path, block: &Block, index: usize) -> PngPlace {
    let dir = md_abs.parent().unwrap_or(Path::new("."));
    if let Some(img) = &block.img {
        let is_png = img.path.to_lowercase().ends_with(".png");
        static SCHEME: OnceLock<Regex> = OnceLock::new();
        let has_scheme = re(&SCHEME, r"(?i)^[a-z]+:").is_match(&img.path);
        if is_png && !has_scheme {
            let abs = std::path::absolute(dir.join(percent_decode(&img.path))).unwrap_or_default();
            return PngPlace { abs, linked: true, rel: String::new() };
        }
    }
    let stem = md_abs.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = format!("{}-{}.png", stem, index + 1);
    PngPlace { abs: dir.join("images").join(&name), linked: false, rel: format!("images/{name}") }
}

/// 画像の行に書かれた `%E5%9B%B3` のような文字を元に戻す。
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        s.split('\n').map(String::from).collect()
    }

    #[test]
    fn 図と見出しと画像の行を拾う() {
        let md = lines("# 題\n\n## 流れ\n```mermaid\nflowchart LR\n  A-->B\n```\n\n![図](images/a-1.png)\n");
        let b = blocks(&md);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].heading, "流れ");
        assert_eq!(b[0].code, "flowchart LR\n  A-->B");
        assert_eq!(b[0].img.as_ref().unwrap().path, "images/a-1.png");
    }

    #[test]
    fn ほかの言語のコードブロックの中は見ない() {
        let md = lines("````md\n```mermaid\nA\n```\n````\n```mermaid\nB\n```");
        let b = blocks(&md);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].code, "B");
    }

    #[test]
    fn 字下げした図は字下げを外す() {
        let md = lines("- 項目\n  ```mermaid\n  A-->B\n  ```");
        let b = blocks(&md);
        assert_eq!(b[0].indent, "  ");
        assert_eq!(b[0].code, "A-->B");
    }

    #[test]
    fn 文字のエスケープを戻す() {
        assert_eq!(percent_decode("images/%E5%9B%B3.png"), "images/図.png");
        assert_eq!(percent_decode("a%2"), "a%2");
    }
}
