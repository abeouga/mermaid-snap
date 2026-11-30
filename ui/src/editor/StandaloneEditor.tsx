// フォルダーを開いていないときに、図だけを編集する画面。コードと設定はこの端末に覚える。
import { useEffect, useRef } from "react";
import { DEFAULT_SETTINGS, Editor, type EditorHandle, type EditorSettings } from "./Editor";
import { KEYS, readJson, writeJson } from "../storage";

const SAMPLE = `flowchart LR
    A[コードをコピー] --> B[左に貼り付け]
    B --> C{図が出た？}
    C -- はい --> D[PNGをコピー]
    C -- いいえ --> E[エラーを見て修正]
    E --> B
    D --> F[資料に貼る]`;

interface Saved extends Partial<EditorSettings> {
  code?: string;
  codeOpen?: boolean;
}

export function StandaloneEditor({ title }: { title?: string }) {
  const editorRef = useRef<EditorHandle>(null);
  const saved = useRef(readJson<Saved>(KEYS.editor, {})).current;
  const initialSettings: EditorSettings = {
    theme: saved.theme ?? DEFAULT_SETTINGS.theme,
    scale: Number(saved.scale) || DEFAULT_SETTINGS.scale,
    transparent: !!saved.transparent,
    smooth: saved.smooth ?? DEFAULT_SETTINGS.smooth,
  };
  const codeOpen = useRef(!!saved.codeOpen);

  function store(settings?: EditorSettings) {
    const editor = editorRef.current;
    if (!editor) return;
    writeJson(KEYS.editor, { ...(settings ?? editor.getSettings()), code: editor.getCode(), codeOpen: codeOpen.current });
  }

  useEffect(() => {
    editorRef.current?.load(saved.code || SAMPLE);
  }, []);

  return (
    <Editor
      ref={editorRef}
      title={title}
      initialSettings={initialSettings}
      initialCodeOpen={codeOpen.current}
      onDirty={() => store()}
      onSettingsChange={(settings, open) => {
        codeOpen.current = open;
        store(settings);
      }}
    />
  );
}
