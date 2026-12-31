// Sounds in an answer, each where the answer names it: a card for those that follow each other, a row each with its name and the
// window's player (Sound.tsx). Nothing plays by itself, and a file is read once it comes near what is in view.
import { useContext, useRef, useState } from "react";
import { fromFile, PicturesCtx, reason, useNear } from "./Pictures";
import { Looped } from "./Sound";

type Named = { alt: string; target: string };

function Row({ alt, target, small, onOpen }: Named & { small?: boolean; onOpen?: (path: string) => void }) {
  const from = useContext(PicturesCtx), [near, setNear] = useState(false), box = useRef<HTMLDivElement>(null);
  const file = target.slice(Math.max(target.lastIndexOf("/"), target.lastIndexOf("\\")) + 1), name = alt || file;
  useNear(box, !near, () => setNear(true));
  // (its file: a click opens it by itself, with its path and its own app)
  const its = onOpen ? <button type="button" className="tz-sound-file" title={`Peek ${target}`} onClick={() => onOpen(target)}>{file}</button> : <span className="tz-sound-file" title={target}>{file}</span>;
  return (
    <div ref={box} data-sound={target} className={`tz-sound ${small ? "small" : ""}`}>
      {!small && <div className="tz-sound-name">{name !== file && <span title={name}>{name}</span>}{its}</div>}
      <div className="tz-sound-play">{near && from?.sound && <Looped name={name} load={() => fromFile(from.sound!, target).catch((e) => { throw reason(e).replace(/^./, (c) => c.toLowerCase()); })} />}</div>
    </div>
  );
}

/** `small`: in a table's cell, the player alone. `onOpen`: opens the file by itself, where there is a project to open it from. */
export function Sounds({ list, small, onOpen }: { list: Named[]; small?: boolean; onOpen?: (path: string) => void }) {
  const all = list.map((s, i) => <Row key={`${i} ${s.target}`} {...s} small={small} onOpen={onOpen} />);
  return small ? <>{all}</> : <figure className="tz-sounds">{all}</figure>;
}
