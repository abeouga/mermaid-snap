// アプリの Rust 側（src/workbench.rs・src/snap.rs）の命令を呼ぶ。
import { invoke } from "@tauri-apps/api/core";
import type { Layout } from "./editor/engine";

export interface PageSummary {
  id: string;
  file: string;
  index: number;
  count: number;
  heading: string;
  hasPng: boolean;
  linked: boolean;
}

export interface PageList {
  /** 開いたフォルダーの場所と名前 */
  repo: string;
  name: string;
  /** git のブランチ（git のフォルダーでなければ空） */
  branch: string;
  pages: PageSummary[];
  /** 最初に開く図から外すフォルダー（.mermaid-snap.json の skipFirst） */
  skipFirst: string[];
  /** .mermaid-snap.json が読めなかったときの知らせ */
  configError: string | null;
}

export interface PageDetail extends PageSummary {
  hash: string;
  code: string;
  png: string;
  layout: Layout | null;
  theme: string | null;
  layoutStale: boolean;
}

export interface SaveResult {
  mdChanged: boolean;
  png: string;
  page: PageDetail;
}

/** CLI（mermaid-snap snap）から渡される仕事 */
export interface SnapJob {
  code: string;
  theme: string;
  scale: number;
  transparent: boolean;
  png: boolean;
}

export type SnapResult =
  | { ok: true; svg: string; code: string; png?: string }
  | { ok: false; error: string };

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  }
}

function sorted(l: PageList): PageList {
  l.pages.sort((a, b) => (a.file === b.file ? a.index - b.index : a.file.localeCompare(b.file, "ja")));
  return l;
}

/** 開いているフォルダーの図の一覧。開いていなければ null */
export async function listPages(): Promise<PageList | null> {
  const l = await call<PageList | null>("list_pages");
  return l && sorted(l);
}

/** フォルダーを選ぶ画面を出して開く。やめたら null */
export async function chooseFolder(): Promise<PageList | null> {
  const l = await call<PageList | null>("choose_folder");
  return l && sorted(l);
}

/** ドラッグ＆ドロップしたフォルダーを開く */
export async function openFolder(path: string): Promise<PageList> {
  return sorted(await call<PageList>("open_folder", { path }));
}

export const loadPage = (id: string) => call<PageDetail>("load_page", { id });

export const savePage = (req: { id: string; hash: string; code: string; png: string; theme: string; layout: Layout }) =>
  call<SaveResult>("save_page", { req });

/** 保存先を選ぶ画面を出して書く。やめたら false */
export async function saveFile(name: string, blob: Blob): Promise<boolean> {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return call<boolean>("save_file", { name, data: btoa(bin) });
}

export const snapJob = () => call<SnapJob>("snap_job");
export const snapDone = (result: SnapResult) => call<void>("snap_done", { result });
