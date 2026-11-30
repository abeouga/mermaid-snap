// 図の一覧の木。フォルダー → ファイル → 図 の順に並べる。ただし、
//   ・中身がファイル 1 つだけのフォルダーは、フォルダーの段を作らずにファイルをそのまま並べる
//     （中身がフォルダー 1 つだけのときは、どこのフォルダーか分からなくなるので段を残す）
//   ・図が 1 つだけのファイルは、ファイルを開く段を作らずに、ファイル名の行を押すとその図を開く
//   ・名前はその段の名前だけ（パスや .md は書かない）
import type { PageSummary } from "../tauri";

export type TreeRow =
  | { kind: "dir"; key: string; name: string; count: number; children: TreeRow[] }
  | { kind: "file"; key: string; name: string; file: string; count: number; children: TreeRow[] }
  | { kind: "page"; key: string; label: string; title: string; page: PageSummary };

interface DirNode {
  path: string;
  dirs: Map<string, DirNode>;
  files: Map<string, PageSummary[]>;
}

export const baseName = (file: string) => file.split("/").pop()!.replace(/\.md$/i, "");
/** file が、フォルダー dirs のどれかの中にあるか（.mermaid-snap.json の skipFirst に使う） */
export function isUnder(file: string, dirs: string[]): boolean {
  return dirs.some((d) => {
    const dir = d.replace(/\\/g, "/").replace(/^\.?\/+|\/+$/g, "");
    return !!dir && file.startsWith(dir + "/");
  });
}

export function filterPages(pages: PageSummary[], query: string): PageSummary[] {
  const q = query.trim().toLowerCase();
  return pages.filter((p) => !q || (p.file + " " + p.heading).toLowerCase().includes(q));
}

function buildDirs(pages: PageSummary[]): DirNode {
  const root: DirNode = { path: "", dirs: new Map(), files: new Map() };
  for (const p of pages) {
    const parts = p.file.split("/");
    parts.pop();
    let node = root;
    for (const seg of parts) {
      if (!node.dirs.has(seg)) node.dirs.set(seg, { path: node.path + seg + "/", dirs: new Map(), files: new Map() });
      node = node.dirs.get(seg)!;
    }
    if (!node.files.has(p.file)) node.files.set(p.file, []);
    node.files.get(p.file)!.push(p);
  }
  return root;
}

const countOf = (n: DirNode): number =>
  [...n.dirs.values()].reduce((s, c) => s + countOf(c), 0) + [...n.files.values()].reduce((s, l) => s + l.length, 0);

function rowsOf(node: DirNode): TreeRow[] {
  const rows: TreeRow[] = [];
  for (const [name, child] of node.dirs) {
    if (child.dirs.size === 0 && child.files.size === 1) {
      rows.push(...rowsOf(child));
      continue;
    }
    rows.push({ kind: "dir", key: "d:" + child.path, name, count: countOf(child), children: rowsOf(child) });
  }
  for (const [file, list] of node.files) {
    if (list.length === 1) {
      const p = list[0];
      rows.push({ kind: "page", key: p.id, label: baseName(file), title: `${file}${p.heading ? "　" + p.heading : ""}`, page: p });
      continue;
    }
    rows.push({
      kind: "file", key: "f:" + file, name: baseName(file), file, count: list.length,
      children: list.map((p) => ({
        kind: "page" as const, key: p.id, label: `${p.index}. ${p.heading || "（見出しなし）"}`,
        title: `${file} の ${p.index}/${p.count} 番目の図`, page: p,
      })),
    });
  }
  return rows;
}

export function buildTree(pages: PageSummary[]): TreeRow[] {
  return rowsOf(buildDirs(pages));
}

/** その図を含む段（フォルダー・ファイル）の key。今の図の段を開いておくのに使う */
export function ancestorKeys(rows: TreeRow[], id: string): string[] {
  return findPath(rows, id) ?? [];
}

function findPath(rows: TreeRow[], id: string): string[] | null {
  for (const r of rows) {
    if (r.kind === "page") {
      if (r.page.id === id) return [];
      continue;
    }
    const inner = findPath(r.children, id);
    if (inner) return [r.key, ...inner];
  }
  return null;
}
