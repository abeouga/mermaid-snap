import { describe, expect, it } from "vitest";
import { clean } from "./engine";

describe("貼り付けたコードから Mermaid のコードだけを取り出す", () => {
  it("```mermaid の囲いと前後の説明文を外す", () => {
    expect(clean("説明\n```mermaid\nflowchart LR\n  A-->B\n```\nあと")).toBe("flowchart LR\n  A-->B");
  });

  it("全体の字下げを外し、改行と BOM をそろえる", () => {
    expect(clean("﻿    flowchart LR\r\n      A-->B")).toBe("flowchart LR\n  A-->B");
  });

  it("囲いが無いコードはそのまま", () => {
    expect(clean("sequenceDiagram\n  A->>B: こんにちは")).toBe("sequenceDiagram\n  A->>B: こんにちは");
  });
});
