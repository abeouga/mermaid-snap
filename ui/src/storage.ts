// この端末に覚えておくもの（localStorage）。読めない・書けないときは無かったことにする。
export const KEYS = {
  /** 図だけを編集する画面のコードと設定 */
  editor: "mermaid-snap:v1",
  /** ワークベンチで、この回に保存した図（フォルダーとブランチごと。キーは「フォルダー
ブランチ」） */
  done: "mermaid-snap:workbench:done:v2",
  /** ワークベンチで最後に開いた図（フォルダーごと） */
  last: "mermaid-snap:workbench:last:v2",
  /** ワークベンチの一覧を折りたたんでいるか */
  sideClosed: "mermaid-snap:workbench:side-closed:v1",
} as const;

export function readJson<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v ? (JSON.parse(v) as T) : fallback;
  } catch {
    return fallback;
  }
}

export function writeJson(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* 覚えられなくても使える */
  }
}

export function readText(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function writeText(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* 覚えられなくても使える */
  }
}
