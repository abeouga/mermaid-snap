// 起動のしかたで画面を選ぶ。
//   #job                   CLI（mermaid-snap snap）の仕事：見えないウィンドウで描いて結果を返す
//   リポジトリを開いたとき  ワークベンチ
//   開いていないとき        図だけを編集する画面
import { useEffect, useState } from "react";
import { Workbench } from "./workbench/Workbench";
import { StandaloneEditor } from "./editor/StandaloneEditor";
import { SnapJobRunner } from "./job/SnapJobRunner";
import { appMode, type AppMode } from "./tauri";

export function App() {
  const isJob = location.hash === "#job";
  const [mode, setMode] = useState<AppMode | null>(null);

  useEffect(() => {
    if (!isJob) appMode().then(setMode, () => setMode("editor"));
  }, [isJob]);

  if (isJob) return <SnapJobRunner />;
  if (mode === "workbench") return <Workbench />;
  if (mode === "editor") return <StandaloneEditor />;
  return null;
}
