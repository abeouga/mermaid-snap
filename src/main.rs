//! Mermaid Snap
//!   mermaid-snap [フォルダー]             ワークベンチを開く（フォルダーは省ける）
//!   mermaid-snap snap <出力> [入力] ...    CLI で SVG・PNG を書き出す
//!
//! CLI を PowerShell や cmd から呼んだときに、終わるのを待って終了コードを受け取れるよう、
//! コンソールのアプリとして作る。ダブルクリックで開いたときに黒い画面を出さないのは、
//! app.manifest の consoleAllocationPolicy と、hide_own_console に任せる。

mod embed;
mod folder;
mod folder_config;
mod markdown;
mod snap;
mod workbench;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("snap") {
        args.remove(0);
        snap::run(args);
    } else {
        hide_own_console();
        workbench::run(args);
    }
}

/// consoleAllocationPolicy が効かない古い Windows では、ダブルクリックすると黒い画面が開くので、
/// それがこのアプリだけのもの（ほかに使っているプロセスがない）なら閉じる。
#[cfg(windows)]
fn hide_own_console() {
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList, GetConsoleWindow};
    unsafe {
        if GetConsoleWindow().is_null() {
            return;
        }
        let mut ids = [0u32; 2];
        if GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) == 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn hide_own_console() {}
