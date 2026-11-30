// engine.js（図の SVG を直接さわる処理）の型。

export type StatusClass = "" | "ok" | "bad";

export interface HistoryState {
  canUndo: boolean;
  canRedo: boolean;
  /** 文字を選んでいて、中央ぞろえのボタンを押せる */
  canAlign: boolean;
  /** 選んだ文字が全部中央ぞろえ（ボタンは「中央ぞろえを解除」になる） */
  aligned: boolean;
}

/** 画面（React）が渡すもの。設定の値を返し、知らせを受け取る。 */
export interface EngineHost {
  getTheme(): string;
  getScale(): number;
  getTransparent(): boolean;
  getSmooth(): string;
  onStatus(text: string, cls: StatusClass): void;
  onHistory(state: HistoryState): void;
  onDrawMode(on: boolean): void;
  /** コードか手直しが変わった */
  onDirty(): void;
  /** クリップボードに書けなかったときに、PNG を画面に出して手でコピーしてもらう */
  onShowImage(dataUrl: string): void;
  /** ファイルを保存する。保存したら true、やめたら false */
  saveFile(name: string, blob: Blob): Promise<boolean>;
}

export interface EngineElements {
  stage: HTMLElement;
  out: HTMLElement;
  src: HTMLTextAreaElement;
  err: HTMLElement;
}

export type Layout = Record<string, unknown>;

export type ExportResult =
  | { ok: true; code: string; layout: Layout; png: string }
  | { ok: false; error: string };

export interface Engine {
  /** 図を読み込んで描く。書けたら true */
  load(code: string, layout?: Layout | null): Promise<boolean>;
  render(): Promise<void>;
  exportDiagram(): Promise<ExportResult>;
  exportSvgText(): string | null;
  copyPng(): Promise<void>;
  savePng(): Promise<void>;
  saveSvg(): Promise<void>;
  destroy(): void;
  hasError(): boolean;
  getCode(): string;
  setTheme(): Promise<void>;
  clearCode(): void;
  undo(): void;
  redo(): void;
  toggleDraw(): void;
  alignCenter(): void;
  resetAll(): void;
  zoomIn(): void;
  zoomOut(): void;
  zoomFit(): void;
}

/** ```mermaid で囲まれていたら中身だけを取り出し、余分な字下げを外す */
export function clean(text: string): string;
export function createEngine(elements: EngineElements, host: EngineHost): Engine;
