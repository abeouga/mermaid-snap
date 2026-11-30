//! 書き出した図に、元の Mermaid のコードと手直しの情報を埋め込む・取り出す。
//! PNG は iTXt チャンク、SVG は `<metadata id="mermaid-snap-source">` に入れる。

use std::collections::HashMap;
use std::sync::OnceLock;

pub const SOURCE_KEY: &str = "mermaid-snap-source";
pub const LAYOUT_KEY: &str = "mermaid-snap-layout";

fn crc_table() -> &'static [u32; 256] {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

fn crc32(parts: &[&[u8]]) -> u32 {
    let t = crc_table();
    let mut c = 0xffff_ffffu32;
    for part in parts {
        for &b in *part {
            c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xffff_ffff
}

pub fn is_png(buf: &[u8]) -> bool {
    buf.len() >= 8 && &buf[1..4] == b"PNG"
}

/// iTXt チャンク（圧縮しない UTF-8 の文字）を、IHDR の直後に入れる。
pub fn png_embed(png: &[u8], entries: &[(&str, &str)]) -> Vec<u8> {
    let ihdr_len = u32::from_be_bytes([png[8], png[9], png[10], png[11]]) as usize;
    let ihdr_end = 8 + 4 + 4 + ihdr_len + 4;
    let mut out = Vec::with_capacity(png.len() + 1024);
    out.extend_from_slice(&png[..ihdr_end]);
    for (key, text) in entries {
        let mut body = Vec::new();
        body.extend_from_slice(key.as_bytes());
        // 区切り、圧縮フラグ、圧縮方式、言語タグの終わり、翻訳キーワードの終わり
        body.extend_from_slice(&[0, 0, 0, 0, 0]);
        body.extend_from_slice(text.as_bytes());
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(b"iTXt");
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&[b"iTXt", &body]).to_be_bytes());
    }
    out.extend_from_slice(&png[ihdr_end..]);
    out
}

/// PNG の iTXt チャンクを、キーワードごとに取り出す。
pub fn png_texts(png: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if !is_png(png) {
        return out;
    }
    let mut p = 8;
    while p + 8 <= png.len() {
        let len = u32::from_be_bytes([png[p], png[p + 1], png[p + 2], png[p + 3]]) as usize;
        let kind = &png[p + 4..p + 8];
        if kind == b"iTXt" && p + 8 + len <= png.len() {
            if let Some((key, text)) = parse_itxt(&png[p + 8..p + 8 + len]) {
                out.insert(key, text);
            }
        }
        if kind == b"IEND" {
            break;
        }
        p += 12 + len;
    }
    out
}

fn parse_itxt(d: &[u8]) -> Option<(String, String)> {
    let z = d.iter().position(|&b| b == 0)?;
    let key = String::from_utf8_lossy(&d[..z]).into_owned();
    let mut q = z + 3; // 区切り、圧縮フラグ、圧縮方式
    q += d.get(q..)?.iter().position(|&b| b == 0)? + 1; // 言語タグ
    q += d.get(q..)?.iter().position(|&b| b == 0)? + 1; // 翻訳キーワード
    Some((key, String::from_utf8_lossy(&d[q..]).into_owned()))
}

pub fn svg_embed(svg: &str, code: &str) -> String {
    let cdata = format!("<![CDATA[{}]]>", code.replace("]]>", "]]]]><![CDATA[>"));
    let meta = format!(r#"<metadata id="{SOURCE_KEY}">{cdata}</metadata>"#);
    match svg.find("<svg").and_then(|s| svg[s..].find('>').map(|e| s + e + 1)) {
        Some(at) => format!("{}{}{}", &svg[..at], meta, &svg[at..]),
        None => svg.to_string(),
    }
}

pub fn svg_extract(svg: &str) -> Option<String> {
    let open = format!(r#"<metadata id="{SOURCE_KEY}">"#);
    let start = svg.find(&open)? + open.len();
    let end = start + svg[start..].find("</metadata>")?;
    // `]]>` を含むコードは CDATA を分けて入れてあるので、CDATA の中身を順につなぐ
    let mut rest = &svg[start..end];
    let mut out = String::new();
    while let Some(s) = rest.find("<![CDATA[") {
        out.push_str(&rest[..s]);
        let body = &rest[s + 9..];
        let e = body.find("]]>").unwrap_or(body.len());
        out.push_str(&body[..e]);
        rest = body.get(e + 3..).unwrap_or("");
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 1x1 の透明な PNG
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0d,
        0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn pngに入れたコードを取り出せる() {
        let out = png_embed(PNG, &[(SOURCE_KEY, "flowchart LR\n  図-->B\n"), (LAYOUT_KEY, "{}")]);
        let t = png_texts(&out);
        assert_eq!(t[SOURCE_KEY], "flowchart LR\n  図-->B\n");
        assert_eq!(t[LAYOUT_KEY], "{}");
    }

    #[test]
    fn svgに入れたコードを取り出せる() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><g/></svg>"#;
        let code = "A-->B\n%% ]]> も入れられる\n";
        let out = svg_embed(svg, code);
        assert!(out.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg"><metadata"#));
        assert_eq!(svg_extract(&out).as_deref(), Some(code));
    }
}
