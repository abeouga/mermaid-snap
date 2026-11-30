// CLI（mermaid-snap snap）の仕事：Rust 側（src/snap.rs）から仕事を受け取り、描いた結果を返す。
// 見えないウィンドウで開くので、画面は編集画面をそのまま使い、描くことだけに使う。
import { useEffect, useRef } from "react";
import { Editor, THEMES, type EditorHandle } from "../editor/Editor";
import { clean } from "../editor/engine";
import { snapDone, snapJob, type SnapResult } from "../tauri";

export function SnapJobRunner() {
  const editorRef = useRef<EditorHandle>(null);

  useEffect(() => {
    const run = async (): Promise<SnapResult> => {
      const job = await snapJob();
      if (!THEMES.some((t) => t.value === job.theme)) return { ok: false, error: "テーマ名が違います: " + job.theme };
      const editor = editorRef.current!;
      const ok = await editor.load(job.code, { theme: job.theme, scale: job.scale || 2, transparent: job.transparent });
      const ex = await editor.exportDiagram();
      if (!ok || !ex.ok) return { ok: false, error: ex.ok ? "図を描けませんでした" : ex.error };
      const svg = editor.exportSvgText();
      if (!svg) return { ok: false, error: "図を描けませんでした" };
      return { ok: true, svg, code: clean(job.code).trim() + "\n", png: job.png ? ex.png : undefined };
    };
    run()
      .catch((e): SnapResult => ({ ok: false, error: String((e as Error)?.message ?? e) }))
      .then(snapDone);
  }, []);

  return <Editor ref={editorRef} />;
}
