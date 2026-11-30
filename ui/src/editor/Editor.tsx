// 図の編集画面：上に設定と書き出し、左にコード、右にプレビュー。
// 図の SVG をさわる処理は engine.js が受け持ち、ここはボタンと設定と、engine への受け渡しだけをする。
import { forwardRef, useEffect, useImperativeHandle, useRef, useState, type ReactNode } from "react";
import { createEngine, type Engine, type ExportResult, type HistoryState, type Layout, type StatusClass } from "./engine";
import { ImageModal } from "./ImageModal";
import { saveFile } from "../tauri";

export const THEMES = [
  { value: "default", label: "default" },
  { value: "neutral", label: "neutral（白黒）" },
  { value: "forest", label: "forest" },
  { value: "base", label: "base" },
];
const SCALES = [
  { value: 2, label: "2倍" },
  { value: 3, label: "3倍" },
  { value: 1, label: "等倍" },
];
const SMOOTHS = [
  { value: "1", label: "補正 1（弱）" },
  { value: "2", label: "補正 2" },
  { value: "3", label: "補正 3" },
  { value: "4", label: "補正 4" },
  { value: "5", label: "補正 5（最強）" },
];

export interface EditorSettings {
  theme: string;
  scale: number;
  transparent: boolean;
  smooth: string;
}

export const DEFAULT_SETTINGS: EditorSettings = { theme: "default", scale: 2, transparent: false, smooth: "3" };

export interface EditorHandle {
  /** 図を読み込む。settings は変えるものだけ渡す。書けたら true */
  load(code: string, settings?: Partial<EditorSettings>, layout?: Layout | null): Promise<boolean>;
  exportDiagram(): Promise<ExportResult>;
  exportSvgText(): string | null;
  getCode(): string;
  getSettings(): EditorSettings;
}

interface Props {
  /** 題名（単体で開いたときだけ出す） */
  title?: string;
  /** 「PNGをコピー」を主ボタン（青）にする。ワークベンチでは「保存して次へ」が主なので外す */
  primaryExport?: boolean;
  initialSettings?: EditorSettings;
  initialCodeOpen?: boolean;
  /** コードか手直しが変わった */
  onDirty?: () => void;
  /** 設定・コード欄の開閉が変わった（単体で開いたときに、この端末に覚えるため） */
  onSettingsChange?: (settings: EditorSettings, codeOpen: boolean) => void;
}

const NO_HISTORY: HistoryState = { canUndo: false, canRedo: false, canAlign: false, aligned: false };

export const Editor = forwardRef<EditorHandle, Props>(function Editor(
  { title, primaryExport = true, initialSettings = DEFAULT_SETTINGS, initialCodeOpen = false, onDirty, onSettingsChange },
  ref,
) {
  const stageRef = useRef<HTMLDivElement>(null);
  const outRef = useRef<HTMLDivElement>(null);
  const srcRef = useRef<HTMLTextAreaElement>(null);
  const errRef = useRef<HTMLPreElement>(null);
  const engineRef = useRef<Engine | null>(null);

  const [settings, setSettings] = useState(initialSettings);
  // engine は描くたびに設定を読むので、最新の値を ref にも持つ
  const settingsRef = useRef(settings);
  const [codeOpen, setCodeOpen] = useState(initialCodeOpen);
  const [status, setStatus] = useState<{ text: string; cls: StatusClass }>({ text: "", cls: "" });
  const [history, setHistory] = useState(NO_HISTORY);
  const [drawMode, setDrawMode] = useState(false);
  const [modalImage, setModalImage] = useState<string | null>(null);

  const onDirtyRef = useRef(onDirty);
  onDirtyRef.current = onDirty;
  const onSettingsRef = useRef(onSettingsChange);
  onSettingsRef.current = onSettingsChange;

  function updateSettings(next: Partial<EditorSettings>) {
    settingsRef.current = { ...settingsRef.current, ...next };
    setSettings(settingsRef.current);
  }

  useEffect(() => {
    const engine = createEngine(
      { stage: stageRef.current!, out: outRef.current!, src: srcRef.current!, err: errRef.current! },
      {
        getTheme: () => settingsRef.current.theme,
        getScale: () => settingsRef.current.scale,
        getTransparent: () => settingsRef.current.transparent,
        getSmooth: () => settingsRef.current.smooth,
        onStatus: (text, cls) => setStatus({ text, cls }),
        onHistory: setHistory,
        onDrawMode: setDrawMode,
        onDirty: () => onDirtyRef.current?.(),
        onShowImage: setModalImage,
        saveFile,
      },
    );
    engineRef.current = engine;
    return () => {
      engine.destroy();
      engineRef.current = null;
    };
  }, []);

  useEffect(() => {
    onSettingsRef.current?.(settings, codeOpen);
  }, [settings, codeOpen]);

  useImperativeHandle(ref, () => ({
    async load(code, next, layout) {
      if (next) updateSettings(next);
      // 画面を作った直後に呼ばれたときは、engine ができるまで待つ
      for (let i = 0; !engineRef.current && i < 100; i++) await new Promise((r) => requestAnimationFrame(r));
      return engineRef.current ? engineRef.current.load(code, layout) : false;
    },
    exportDiagram: () => engineRef.current!.exportDiagram(),
    exportSvgText: () => engineRef.current?.exportSvgText() ?? null,
    getCode: () => engineRef.current?.getCode() ?? "",
    getSettings: () => settingsRef.current,
  }));

  const engine = () => engineRef.current;
  const scales = SCALES.some((s) => s.value === settings.scale)
    ? SCALES
    : [...SCALES, { value: settings.scale, label: `${settings.scale}倍` }];

  return (
    <div className="editor">
      <div className="editor-head">
        {title && <h1>{title}</h1>}
        {/* 描けた・書き間違い・コピーしたなどの知らせ */}
        <span className={"status " + status.cls} role="status">{status.text}</span>
        <div className="tools">
          <label className="opt">
            テーマ
            <select
              value={settings.theme}
              onChange={(e) => {
                updateSettings({ theme: e.target.value });
                engine()?.setTheme();
                onDirtyRef.current?.();
              }}
            >
              {THEMES.map((t) => <option key={t.value} value={t.value}>{t.label}</option>)}
            </select>
          </label>
          <label className="opt">
            画質
            <select value={settings.scale} onChange={(e) => updateSettings({ scale: Number(e.target.value) })}>
              {scales.map((s) => <option key={s.value} value={s.value}>{s.label}</option>)}
            </select>
          </label>
          <label className="opt">
            <input type="checkbox" checked={settings.transparent} onChange={(e) => updateSettings({ transparent: e.target.checked })} />
            背景透過
          </label>
          <button className={primaryExport ? "primary" : undefined} type="button" onClick={() => engine()?.copyPng()}>PNGをコピー</button>
          <button type="button" onClick={() => engine()?.savePng()}>PNG保存</button>
          <button type="button" onClick={() => engine()?.saveSvg()}>SVG保存</button>
        </div>
      </div>

      <div className={"editor-body" + (codeOpen ? "" : " collapsed")}>
        <section className="pane">
          {!codeOpen && (
            <button className="expand" type="button" aria-expanded="false" title="コード欄を開く" onClick={() => { setCodeOpen(true); setTimeout(() => srcRef.current?.focus()); }}>
              ▶<span>コード</span>
            </button>
          )}
          <div className="pane-head" hidden={!codeOpen}>
            <div className="head-btns">
              <button type="button" onClick={() => engine()?.clearCode()}>クリア</button>
              <button type="button" title="コード欄を折りたたむ" onClick={() => setCodeOpen(false)}>折りたたむ</button>
            </div>
          </div>
          {/* コードは engine が持つ（図の上での書き換えを、コード欄の取り消しの履歴にも入れるため） */}
          <textarea id="src" ref={srcRef} spellCheck={false} aria-label="Mermaidコード" hidden={!codeOpen} />
          <pre id="err" ref={errRef} hidden={!codeOpen} />
        </section>

        <section className="pane">
          {/* 道具は「線」「履歴」「文字」「表示」の組に分け、めったに使わない「すべて戻す」は「その他」に入れる */}
          <div className="pane-head zoom">
            <div className="group" role="group" aria-label="線">
              <button type="button" aria-pressed={drawMode} onClick={() => engine()?.toggleDraw()}
                title="線の上から描き始めて、ドラッグで経路を描きます。放すと両端の箱につながり、なめらかな曲線に整えます。線をダブルクリックすると自動の経路に戻ります。">
                線を描く
              </button>
              <select aria-label="線の補正の強さ" title="線の補正の強さ" value={settings.smooth} onChange={(e) => updateSettings({ smooth: e.target.value })}>
                {SMOOTHS.map((s) => <option key={s.value} value={s.value}>{s.label}</option>)}
              </select>
            </div>
            <div className="group" role="group" aria-label="履歴">
              <button type="button" title="線や位置の変更を 1 つ戻します（Ctrl+Z）" disabled={!history.canUndo} onClick={() => engine()?.undo()}>戻す</button>
              <button type="button" title="戻した変更をやり直します（Ctrl+Y／Ctrl+Shift+Z）" disabled={!history.canRedo} onClick={() => engine()?.redo()}>やり直す</button>
            </div>
            <button type="button" disabled={!history.canAlign} onClick={() => engine()?.alignCenter()}
              title="図の文字をクリックして選び（Ctrl+クリックでまとめて選べます）、押すと選んだ文字だけを中央にそろえます。もう一度押すと元のそろえに戻します">
              {history.aligned ? "中央ぞろえを解除" : "中央ぞろえ"}
            </button>
            <MoreMenu>
              <button type="button" title="この図で手で描いた線と、動かした表・枠・ラベル・多重度を、すべて自動の位置に戻します（Ctrl+Z で取り消せます）"
                onClick={() => engine()?.resetAll()}>
                線と位置をすべて戻す
              </button>
            </MoreMenu>
            <div className="group view" role="group" aria-label="表示">
              <button type="button" aria-label="縮小" onClick={() => engine()?.zoomOut()}>−</button>
              <button type="button" onClick={() => engine()?.zoomFit()}>全体表示</button>
              <button type="button" aria-label="拡大" onClick={() => engine()?.zoomIn()}>＋</button>
            </div>
          </div>
          <div className="stage" id="stage" ref={stageRef} title="マウスホイールで拡大・縮小">
            <div id="out" ref={outRef} className="fit" />
          </div>
        </section>
      </div>

      {modalImage && <ImageModal src={modalImage} onClose={() => setModalImage(null)} />}
    </div>
  );
});

/** めったに使わない操作を入れる「その他」。項目を押す・外をクリックする・Esc で閉じる */
function MoreMenu({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const boxRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => { if (!boxRef.current?.contains(e.target as Node)) setOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  return (
    <div className="more" ref={boxRef}>
      <button type="button" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((o) => !o)}>その他</button>
      {open && <div className="more-menu" role="menu" onClick={() => setOpen(false)}>{children}</div>}
    </div>
  );
}
