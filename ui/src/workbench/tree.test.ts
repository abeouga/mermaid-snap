import { describe, expect, it } from "vitest";
import { ancestorKeys, buildTree, filterPages, isUnder } from "./tree";
import type { PageSummary } from "../tauri";

const page = (file: string, index: number, count: number, heading = ""): PageSummary => ({
  id: `${file}#${index}`, file, index, count, heading, hasPng: false, linked: false,
});

const pages = [
  page("README.md", 1, 1),
  page("ユースケース/EC/ログイン.md", 1, 2, "流れ"),
  page("ユースケース/EC/ログイン.md", 2, 2, "構成"),
  page("ユースケース/EC/ログアウト.md", 1, 1),
  page("クラス図/全体.md", 1, 1),
];

describe("図の一覧の木", () => {
  const rows = buildTree(pages);

  it("中身がファイル 1 つだけのフォルダーは段を作らない", () => {
    // クラス図/ はファイル 1 つだけなので、ファイルが直に並ぶ
    expect(rows.some((r) => r.kind === "dir" && r.name === "クラス図")).toBe(false);
    expect(rows.some((r) => r.kind === "page" && r.label === "全体")).toBe(true);
  });

  it("中身がフォルダー 1 つだけのフォルダーは段を残す", () => {
    const uc = rows.find((r) => r.kind === "dir" && r.name === "ユースケース");
    expect(uc).toBeTruthy();
  });

  it("図が 1 つだけのファイルはファイル名の行で開き、複数ならファイルの段を作る", () => {
    const uc = rows.find((r) => r.kind === "dir" && r.name === "ユースケース")!;
    if (uc.kind !== "dir") throw new Error();
    const ec = uc.children.find((r) => r.kind === "dir" && r.name === "EC")!;
    if (ec.kind !== "dir") throw new Error();
    expect(ec.children.map((r) => (r.kind === "page" ? "page:" + r.label : r.kind + ":" + r.name))).toEqual([
      "file:ログイン",
      "page:ログアウト",
    ]);
  });

  it("今の図を含む段の key を返す", () => {
    expect(ancestorKeys(rows, "ユースケース/EC/ログイン.md#2")).toEqual(["d:ユースケース/", "d:ユースケース/EC/", "f:ユースケース/EC/ログイン.md"]);
    expect(ancestorKeys(rows, "README.md#1")).toEqual([]);
  });

  it("最初に開く図から外すフォルダーの中かを見る", () => {
    expect(isUnder("アーカイブ/古い.md", ["アーカイブ"])).toBe(true);
    expect(isUnder("ユースケース/EC/ログイン.md", ["ユースケース/EC/"])).toBe(true);
    expect(isUnder("アーカイブ2/a.md", ["アーカイブ"])).toBe(false);
    expect(isUnder("README.md", [""])).toBe(false);
  });

  it("ファイル名と見出しで絞り込む", () => {
    expect(filterPages(pages, "構成").map((p) => p.id)).toEqual(["ユースケース/EC/ログイン.md#2"]);
    expect(filterPages(pages, "  ").length).toBe(pages.length);
  });
});
