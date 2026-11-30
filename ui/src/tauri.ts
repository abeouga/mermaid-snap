// アプリの Rust 側（src/workbench.rs・src/snap.rs）の命令を呼ぶ。
import { invoke } from "@tauri-apps/api/core";
import type { Layout } from "./editor/engine";

export type AppMode = "workbench" | "editor";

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
  repo: string;
  branch: string;
  pages: PageSummary[];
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

export const appMode = () => call<AppMode>("app_mode");

export async function listPages(): Promise<PageList> {
  const l = await call<PageList>("list_pages");
  l.pages.sort((a, b) => (a.file === b.file ? a.index - b.index : a.file.localeCompare(b.file, "ja")));
  return l;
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
