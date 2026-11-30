// ワークベンチ：リポジトリの .md にある図を 1 つずつ開き、直して「保存して次へ」で書き戻す。
import { useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Editor, type EditorHandle } from "../editor/Editor";
import { PageTree } from "./PageTree";
import { ancestorKeys, buildTree, filterPages, topDir } from "./tree";
import { listPages, loadPage, savePage, type PageDetail, type PageList } from "../tauri";
import { KEYS, readJson, readText, writeJson, writeText } from "../storage";

type Msg = { text: string; cls: "" | "ok" | "bad" | "warn" };
/** ブランチごとに、この回で保存した図の ID と時刻 */
type Done = Record<string, Record<string, number>>;

const TITLE = "Mermaid Snap ワークベンチ";

export function Workbench() {
  const editorRef = useRef<EditorHandle>(null);
  const [list, setList] = useState<PageList | null>(null);
  const [listError, setListError] = useState(false);
  const [current, setCurrent] = useState<PageDetail | null>(null);
  const [dirty, setDirtyState] = useState(false);
  const [msg, setMsgState] = useState<Msg>({ text: "", cls: "" });
  const [notes, setNotes] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [sideClosed, setSideClosed] = useState(() => readText(KEYS.sideClosed) === "1");
  const [done, setDone] = useState<Done>(() => readJson<Done>(KEYS.done, {}));
  const [openKeys, setOpenKeys] = useState<Set<string>>(() => new Set());

  const pages = list?.pages ?? [];
  const branch = list?.branch ?? "";
  const visible = useMemo(() => filterPages(pages, query), [pages, query]);
  const rows = useMemo(() => buildTree(visible), [visible]);
  const savedHere = done[branch] ?? {};

  // 非同期の処理やキー操作から、いつも最新の値を読めるようにする
  const s = useRef({ list, current, dirty, visible, busy: false, branch });
  s.current = { ...s.current, list, current, dirty, visible, branch };

  const setMsg = (text: string, cls: Msg["cls"] = "") => setMsgState({ text, cls });
  function setDirty(on: boolean) {
    s.current.dirty = on;
    setDirtyState(on);
  }

  function neighbor(step: number) {
    const all = s.current.list?.pages ?? [];
    const order = s.current.visible.length ? s.current.visible : all;
    const cur = s.current.current;
    const i = cur ? order.findIndex((p) => p.id === cur.id) : -1;
    return order[i + step] ?? null;
  }

  async function open(id: string | undefined, force = false) {
    if (!id || s.current.busy) return;
    if (s.current.dirty && !force && !confirm("保存していない変更があります。捨ててほかの図を開きますか？")) return;
    s.current.busy = true;
    setMsg("読み込み中…");
    try {
      const page = await loadPage(id);
      s.current.current = page;
      setCurrent(page);
      const ok = await editorRef.current!.load(page.code, { theme: page.theme || "default", scale: 1 }, page.layout);
      setDirty(false);
      const n: string[] = [];
      if (page.layoutStale) n.push("PNG を作った後に .md のコードが変わったので、PNG に入っていた手直し（線・位置）は戻していません。");
      if (page.hasPng && !page.layout && !page.layoutStale) n.push("この PNG には手直しの情報が入っていません（ワークベンチより前に作った PNG）。保存すると今の図で書き直します。");
      if (!page.linked) n.push("この図の下にはまだ画像がありません。保存すると .md の図の下に画像の行を足します。");
      setNotes(n);
      writeText(KEYS.last, id);
      setMsg(ok ? "" : "Mermaid の書き間違いがあります", ok ? "" : "bad");
    } catch (e) {
      setMsg((e as Error).message, "bad");
    } finally {
      s.current.busy = false;
    }
  }

  async function saveCurrent(): Promise<boolean> {
    const cur = s.current.current;
    const editor = editorRef.current;
    if (!cur || !editor) return false;
    setMsg("保存中…");
    const ex = await editor.exportDiagram();
    if (!ex.ok) {
      setMsg("保存できません：" + ex.error, "bad");
      return false;
    }
    const r = await savePage({ id: cur.id, hash: cur.hash, code: ex.code, png: ex.png, theme: editor.getSettings().theme, layout: ex.layout });
    s.current.current = r.page;
    setCurrent(r.page);
    setList((l) => l && { ...l, pages: l.pages.map((p) => (p.id === r.page.id ? { ...p, hasPng: true, linked: true } : p)) });
    setDone((d) => {
      const next = { ...d, [s.current.branch]: { ...(d[s.current.branch] ?? {}), [r.page.id]: Date.now() } };
      writeJson(KEYS.done, next);
      return next;
    });
    setDirty(false);
    setMsg(`保存しました（${r.mdChanged ? ".md と " : ""}${r.png}）`, "ok");
    return true;
  }

  async function saveAndGo(step: number) {
    if (s.current.busy || !s.current.current) return;
    s.current.busy = true;
    let ok = false;
    try {
      ok = await saveCurrent();
    } catch (e) {
      setMsg((e as Error).message, "bad");
    } finally {
      s.current.busy = false;
    }
    if (!ok || !step) return;
    const next = neighbor(step);
    if (next) await open(next.id, true);
    else setMsg("最後の図まで保存しました", "ok");
  }

  function go(step: number) {
    const n = neighbor(step);
    if (n) open(n.id);
  }

  /** 一覧を読み直す。pull やブランチの切り替えの後は、今の図も読み直す（編集中なら知らせるだけ） */
  async function reloadList(quiet = false) {
    if (s.current.busy) return;
    try {
      const l = await listPages();
      const changed = l.branch !== s.current.branch;
      if (quiet && !changed) return;
      s.current.list = l;
      setList(l);
      const cur = s.current.current;
      if (!cur) return;
      if (s.current.dirty) {
        setMsg(changed ? `ブランチが ${l.branch} に変わりました。今の変更は保存できないので、読み直してください` : "一覧を読み直しました（今の図は編集中なので読み直していません）", "warn");
        return;
      }
      const still = l.pages.find((p) => p.id === cur.id);
      await open(still ? still.id : l.pages[0]?.id, true);
      setMsg(changed ? `ブランチ ${l.branch} を読み直しました` : "読み直しました", "ok");
    } catch (e) {
      if (!quiet) setMsg((e as Error).message, "bad");
    }
  }

  // 最初に一覧を読み、前に開いた図（無ければ「アーカイブ」以外の最初の図）を開く
  useEffect(() => {
    (async () => {
      try {
        const l = await listPages();
        s.current.list = l;
        s.current.branch = l.branch;
        setList(l);
        const want = readText(KEYS.last);
        const first = l.pages.find((p) => p.id === want) ?? l.pages.find((p) => topDir(p.file) !== "アーカイブ") ?? l.pages[0];
        if (first) await open(first.id, true);
      } catch (e) {
        setListError(true);
        setMsg((e as Error).message, "bad");
      }
    })();
  }, []);

  // キー操作：Ctrl+Enter（保存して次へ）、Ctrl+Shift+Enter（前へ）、Ctrl+S（保存）。
  // Ctrl+Z／Ctrl+Y は編集画面（engine）が受け持つ
  const actions = useRef({ saveAndGo, go, reloadList });
  actions.current = { saveAndGo, go, reloadList };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key === "Enter") {
        e.preventDefault();
        if (e.shiftKey) actions.current.go(-1);
        else actions.current.saveAndGo(1);
      } else if (mod && (e.key === "s" || e.key === "S")) {
        e.preventDefault();
        actions.current.saveAndGo(0);
      }
    };
    // ウィンドウに戻ってきたとき、ブランチが変わっていたら読み直す
    const onFocus = () => actions.current.reloadList(true);
    document.addEventListener("keydown", onKey, true);
    window.addEventListener("focus", onFocus);
    // 保存していない変更があるまま閉じようとしたら確かめる
    const unlisten = getCurrentWindow().onCloseRequested((e) => {
      if (s.current.dirty && !confirm("保存していない変更があります。捨てて閉じますか？")) e.preventDefault();
    });
    return () => {
      document.removeEventListener("keydown", onKey, true);
      window.removeEventListener("focus", onFocus);
      unlisten.then((f) => f());
    };
  }, []);

  // 今の図の段を開き、一覧の見える所に出す
  useEffect(() => {
    if (!current) return;
    const keys = ancestorKeys(buildTree(pages), current.id);
    if (keys.some((k) => !openKeys.has(k))) setOpenKeys((o) => new Set([...o, ...keys]));
    requestAnimationFrame(() => document.querySelector('.item[aria-current="true"]')?.scrollIntoView({ block: "nearest" }));
  }, [current?.id, pages]);

  useEffect(() => {
    document.title = (dirty ? "● " : "") + TITLE;
  }, [dirty]);

  function setSide(closed: boolean) {
    setSideClosed(closed);
    writeText(KEYS.sideClosed, closed ? "1" : "");
  }

  const fileText = current ? current.file : listError ? "一覧を読めません" : list && !pages.length ? "図が見つかりません" : "読み込み中…";
  const savedCount = pages.filter((p) => savedHere[p.id]).length;

  return (
    <div className={"wb" + (sideClosed ? " side-closed" : "")}>
      <header className="wb-head">
        <h1>{TITLE}</h1>
        <span className="branch" title={list?.repo}>{list ? (branch ? "ブランチ " + branch : "ブランチ不明") : "…"}</span>
        <button type="button" title="リポジトリの一覧と今の図を読み直す（pull やブランチの切り替えの後に）"
          onClick={() => {
            if (s.current.dirty && !confirm("保存していない変更があります。捨てて読み直しますか？")) return;
            setDirty(false);
            reloadList();
          }}>
          ↻ 読み直す
        </button>
        <div className="where">
          <span className="file">{fileText}</span>
          <span className="sub">
            {current && `図 ${current.index} / ${current.count}　${current.heading || ""}　→ ${current.png}${current.hasPng ? "" : "（まだ無い）"}`}
          </span>
        </div>
        <span className={"msg " + msg.cls}>{msg.text}</span>
        <div className="nav">
          <button type="button" title="前の図へ（Ctrl+Shift+Enter）" disabled={!neighbor(-1)} onClick={() => go(-1)}>← 前へ</button>
          <button type="button" title="保存しないで次の図へ" disabled={!neighbor(1)} onClick={() => go(1)}>保存せず次へ</button>
          <button type="button" title="この図のコードと PNG を書き込む（Ctrl+S）" disabled={!current} onClick={() => saveAndGo(0)}>保存<kbd>Ctrl+S</kbd></button>
          <button type="button" className="primary" title="保存して次の図へ（Ctrl+Enter）" disabled={!current} onClick={() => saveAndGo(1)}>
            保存して次へ →<kbd>Ctrl+Enter</kbd>
          </button>
        </div>
      </header>

      <aside className="side">
        {sideClosed ? (
          <button className="side-expand" type="button" aria-expanded="false" title="図の一覧を開く" onClick={() => setSide(false)}>
            ▶<span>図の一覧</span>
          </button>
        ) : (
          <>
            <div className="side-head">
              <span>図の一覧</span>
              <button type="button" title="図の一覧を折りたたむ" onClick={() => setSide(true)}>◀ 折りたたむ</button>
            </div>
            <div className="filters">
              <input type="search" placeholder="ファイル名・見出しで絞り込む" aria-label="絞り込み" value={query} onChange={(e) => setQuery(e.target.value)} />
              <span className="count">{`${visible.length} / ${pages.length} 個の図を表示　この回で保存 ${savedCount} 個`}</span>
            </div>
            <PageTree rows={rows} currentId={current?.id ?? null} dirty={dirty} saved={savedHere}
              openKeys={openKeys} forceOpen={!!query.trim()}
              onToggle={(key, isOpen) => setOpenKeys((o) => {
                if (o.has(key) === isOpen) return o;
                const n = new Set(o);
                if (isOpen) n.add(key); else n.delete(key);
                return n;
              })}
              onOpen={(id) => open(id)} />
          </>
        )}
      </aside>

      <main className="wb-main">
        {notes.length > 0 && <div className="notice">{notes.join("　")}</div>}
        <Editor ref={editorRef} onDirty={() => { if (s.current.current && !s.current.busy) setDirty(true); }} />
      </main>
    </div>
  );
}
