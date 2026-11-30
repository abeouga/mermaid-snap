// 起動のしかたで画面を選ぶ。
//   #job   CLI（mermaid-snap snap）の仕事：見えないウィンドウで描いて結果を返す
//   ほか   ワークベンチ（フォルダーを開いていなければ、開くよう案内し、図だけを編集できる）
import { Workbench } from "./workbench/Workbench";
import { SnapJobRunner } from "./job/SnapJobRunner";

export function App() {
  return location.hash === "#job" ? <SnapJobRunner /> : <Workbench />;
}
