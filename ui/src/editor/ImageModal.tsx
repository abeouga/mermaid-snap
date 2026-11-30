// クリップボードに書けなかったときに、PNG を出して、右クリックでコピー・保存してもらう。
export function ImageModal({ src, onClose }: { src: string; onClose: () => void }) {
  return (
    <div className="modal" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="box">
        <p>この環境では直接コピーができませんでした。画像を右クリックして「画像をコピー」してください。</p>
        <div className="imgwrap"><img src={src} alt="生成した図のPNG" /></div>
        <button type="button" onClick={onClose}>閉じる</button>
      </div>
    </div>
  );
}
