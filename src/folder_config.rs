//! 開いたフォルダーの設定（フォルダーの直下の `.mermaid-snap.json`）。
//! リポジトリと一緒に共有するので、どの PC で開いても同じ決まりで PNG を作る。
//!
//! ```json
//! {
//!   "png": "images/{name}-{n}.png",
//!   "skipFirst": ["アーカイブ"]
//! }
//! ```

use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = ".mermaid-snap.json";

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FolderConfig {
    /// 画像の行が無い図の PNG を作る場所。`.md` のフォルダーから見たパスで、
    /// `{name}`（.md の名前）と `{n}`（その .md の何番目の図か）を使える。
    pub png: String,
    /// 最初に開く図から外すフォルダー（開いたフォルダーから見たパス）。
    pub skip_first: Vec<String>,
}

impl Default for FolderConfig {
    fn default() -> Self {
        Self { png: "images/{name}-{n}.png".into(), skip_first: Vec::new() }
    }
}

impl FolderConfig {
    /// 設定を読む。ファイルが無ければ既定の値。書き間違いがあれば、既定の値とその知らせを返す。
    pub fn load(root: &Path) -> (Self, Option<String>) {
        let path = root.join(FILE_NAME);
        let Ok(text) = fs::read_to_string(&path) else { return (Self::default(), None) };
        let parsed = serde_json::from_str::<Self>(text.trim_start_matches('\u{feff}'))
            .map_err(|e| e.to_string())
            .and_then(|c| c.validate().map(|_| c));
        match parsed {
            Ok(c) => (c, None),
            Err(e) => (Self::default(), Some(format!("{FILE_NAME} を読めないので、既定の設定で開きました（{e}）"))),
        }
    }

    fn validate(&self) -> Result<(), String> {
        let sample = self.png.replace("{name}", "a").replace("{n}", "1");
        let p = Path::new(&sample);
        if !sample.to_lowercase().ends_with(".png") {
            return Err("png は .png で終わるパスにしてください".into());
        }
        if p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir)) {
            return Err("png は .md のフォルダーから下のパスにしてください（.. や C:\\ は使えません）".into());
        }
        Ok(())
    }

    /// その図の PNG の場所（.md のフォルダーから見たパス。区切りは /）。
    pub fn png_rel(&self, md_name: &str, n: usize) -> String {
        self.png.replace("{name}", md_name).replace("{n}", &n.to_string()).replace('\\', "/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str, json: Option<&str>) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("mermaid-snap-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        if let Some(j) = json {
            fs::write(root.join(FILE_NAME), j).unwrap();
        }
        root
    }

    #[test]
    fn ファイルが無ければ既定の値() {
        let root = temp("none", None);
        assert_eq!(FolderConfig::load(&root), (FolderConfig::default(), None));
        assert_eq!(FolderConfig::default().png_rel("ログイン", 2), "images/ログイン-2.png");
    }

    #[test]
    fn 書いた値を使う() {
        let root = temp("set", Some(r#"{ "png": "assets/{name}_{n}.png", "skipFirst": ["アーカイブ"] }"#));
        let (c, err) = FolderConfig::load(&root);
        assert!(err.is_none());
        assert_eq!(c.png_rel("図", 3), "assets/図_3.png");
        assert_eq!(c.skip_first, vec!["アーカイブ".to_string()]);
    }

    #[test]
    fn 片方だけ書けば残りは既定の値() {
        let root = temp("partial", Some(r#"{ "skipFirst": ["old"] }"#));
        let (c, _) = FolderConfig::load(&root);
        assert_eq!(c.png, FolderConfig::default().png);
    }

    #[test]
    fn 書き間違いは既定の値で知らせる() {
        for (name, json) in [
            ("broken", "{ png: "),
            ("unknown", r#"{ "pngs": "a.png" }"#),
            ("outside", r#"{ "png": "../{name}.png" }"#),
            ("notpng", r#"{ "png": "images/{name}.jpg" }"#),
        ] {
            let (c, err) = FolderConfig::load(&temp(name, Some(json)));
            assert_eq!(c, FolderConfig::default(), "{name}");
            assert!(err.is_some(), "{name}");
        }
    }
}
