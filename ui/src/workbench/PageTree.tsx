// 左の図の一覧。印は ✓（この回で保存した）、▣（PNG あり）、○（PNG なし）、●（保存していない変更）。
import type { TreeRow } from "./tree";
import type { PageSummary } from "../tauri";

interface Props {
  rows: TreeRow[];
  currentId: string | null;
  dirty: boolean;
  saved: Record<string, number>;
  /** 開いている段。絞り込んでいるときは全部開く */
  openKeys: Set<string>;
  forceOpen: boolean;
  onToggle(key: string, open: boolean): void;
  onOpen(id: string): void;
}

function Mark({ page, current, dirty, saved }: { page: PageSummary; current: boolean; dirty: boolean; saved: boolean }) {
  if (current && dirty) return <span className="mark dirty" title="保存していない変更">●</span>;
  if (saved) return <span className="mark saved" title="この回で保存した">✓</span>;
  if (page.hasPng) return <span className="mark png" title="PNG あり">▣</span>;
  return <span className="mark none" title="PNG なし">○</span>;
}

const indent = (depth: number) => ({ paddingLeft: 8 + depth * 14 });

export function PageTree(props: Props) {
  const { currentId, dirty, saved, openKeys, forceOpen, onToggle, onOpen } = props;

  function render(rows: TreeRow[], depth: number) {
    return rows.map((r) => {
      if (r.kind === "page") {
        const current = r.page.id === currentId;
        return (
          <button key={r.key} type="button" className="item" aria-current={current || undefined}
            title={r.title} style={indent(depth)} onClick={() => onOpen(r.page.id)}>
            <Mark page={r.page} current={current} dirty={dirty} saved={!!saved[r.page.id]} />
            <span className="t">{r.label}</span>
          </button>
        );
      }
      return (
        <details key={r.key} className={r.kind} open={forceOpen || openKeys.has(r.key)}
          onToggle={(e) => { if (!forceOpen) onToggle(r.key, e.currentTarget.open); }}>
          <summary style={indent(depth)} title={r.kind === "file" ? r.file : undefined}>
            {r.name}<span className="n">{r.count}</span>
          </summary>
          {render(r.children, depth + 1)}
        </details>
      );
    });
  }

  return <nav className="tree" aria-label="図の一覧">{render(props.rows, 0)}</nav>;
}
