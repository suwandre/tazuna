"""Draw the README's Windows cards from the published 0.9.0 trials. No benchmark runs.

    python docs/benchmarks/windows.py            both cards into docs/img/
    python docs/benchmarks/windows.py --numbers  print the medians, draw nothing

The font, the mark and the single-machine card are those of tazuna-0424.html, drawn in a headless Edge or Chrome; the
overview is that report's, for one machine. The metrics are snapshot.py's 17 but for two: `peak_mib` in the session and
sustained rows is the launch's peak (pc_screen.startup stops sampling at the first input), so these two are the
footprint at the session's end.
"""

import base64
import json
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

from snapshot import NAMES

HERE = Path(__file__).resolve().parent
ROWS = HERE.parents[1] / "bench" / "realwork" / "pc-090-windows"
IMG = HERE.parent / "img"
BROWSERS = ("msedge", "google-chrome", "chromium", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
# Two of Codex's ten idle windows ended in a slow exit. Any other incomplete set stops the script.
SHORT = {("idle", "codex"): 8, ("idleCPU", "codex"): 8}


def collect():
    metrics = {}

    def add(key, label, unit, note, file, field, n, **filters):
        groups = {}
        for row in map(json.loads, (ROWS / f"{file}.jsonl").read_text(encoding="utf-8").splitlines()):
            if row.get("error") or row.get("stream_error") or row["setup"] not in NAMES:
                continue
            if all(row[k] == v for k, v in filters.items()):
                groups.setdefault(row["setup"], []).append(field(row) if callable(field) else row[field])
        for setup, values in groups.items():
            assert len(values) == SHORT.get((key, setup), n), (key, setup, len(values))
        values = {k: statistics.median(v) for k, v in groups.items()}
        assert "tazuna" in values and "claude" in values and min(values.values()) > 0
        metrics[key] = dict(label=label, unit=unit, note=note, n=n, values=values)

    def at_end(row):
        return row["checkpoints"][-1]["footprint_mib"]

    add("idle", "Idle memory", "MiB", "Private working set over 30 seconds with an empty prompt. Codex: 8 runs.",
        "ac-idle", "footprint_mib", 10)
    add("warm", "Warm startup", "ms", "Launch to first input sent, with the file cache warm. Input echo verified.",
        "startup", "sent_ms", 20)
    add("cold", "Cold startup", "ms", "Launch to first input sent after evicting CLI files from cache.", "cold", "sent_ms", 20)
    add("echo", "First visible input", "ms", "Warm launch to the first typed marker on screen.", "startup", "ready_ms", 20)
    add("launch", "Startup peak memory", "MiB", "Peak working set at warm launch.", "startup", "peak_mib", 20)
    add("idleCPU", "Idle CPU time", "ms", "Process tree CPU time over 30 seconds at an empty prompt. Codex: 8 runs.",
        "ac-idle", "idle_cpu_ms", 10)
    for count in (1, 3, 5, 10):
        add(f"p{count}", "1 session" if count == 1 else f"{count} parallel sessions", "MiB",
            "Peak combined working set during the concurrent test.", "concurrent", "sampled_peak_mib", 3, count=count)
    for read, prefix, task in [(False, "reply", "One reply"), (True, "read", "File read")]:
        add(prefix, f"{task} · peak memory", "MiB", "Peak working set.", "work", "peak_mib", 3, read=read)
        add(prefix + "CPU", f"{task} · CPU time", "ms", "Process tree CPU time.", "work", "cpu_ms", 3, read=read)
    add("turns", "After 100 turns · memory", "MiB", "Private working set at the end of 100 turns.", "session", at_end, 3)
    add("steady", "After 10 minutes · memory", "MiB", "Private working set after a reply every 10 seconds.",
        "sustained-ac", at_end, 3)
    add("steadyCPU", "10 minutes · CPU time", "ms", "Process tree CPU time with a reply every 10 seconds.",
        "sustained-ac", "cpu_ms", 3)
    return metrics


OVERVIEW = r"""
async function windowsOverview(){
  await document.fonts.ready;
  const panels=featured.map(([key,label])=>[key,key==='turns'?'After 100 turns · memory':label]);
  const counts=[0,2,4].map(i=>Math.max(...panels.slice(i,i+2).map(([key])=>ordered(PC.windows[key]).length)));
  const gridTop=112,rowHs=counts.map(n=>58+n*25),rowYs=[gridTop,gridTop+rowHs[0],gridTop+rowHs[0]+rowHs[1]];
  const gridBottom=rowYs[2]+rowHs[2],W=1040,H=gridBottom+74,scale=2;
  const c=document.createElement('canvas');c.width=W*scale;c.height=H*scale;
  const x=c.getContext('2d');x.scale(scale,scale);
  const text=(s,px,py,font,fill,align='left')=>{
    x.font=font+' Geist, sans-serif';x.fillStyle=fill;x.textAlign=align;x.fillText(s,px,py);x.textAlign='left';
    return px+x.measureText(s).width;
  };
  x.fillStyle='#171613';x.fillRect(0,0,W,H);

  x.strokeStyle='rgba(236,232,223,.045)';x.lineWidth=1;
  for(let gx=686;gx<=1012;gx+=28){x.beginPath();x.moveTo(gx+.5,0);x.lineTo(gx+.5,96);x.stroke()}
  for(let gy=14;gy<96;gy+=28){x.beginPath();x.moveTo(648,gy+.5);x.lineTo(1024,gy+.5);x.stroke()}

  paintMark(x,38,38,3.6);
  const tw=text('tazuna',62,47,'650 27px','#ece8df');
  text('/',tw+12,46,'500 24px','#8c877d');
  text('PC benchmarks on Windows',tw+30,47,'590 25px','#d2cdc2');
  text('v0.9.0 · Dec 23, 2026',1012,45,'650 12px','#a29d95','right');
  let end=text('Tazuna: lowest median in ',28,88,'500 15px','#a29d95');
  end=text(`${wins('windows')} of ${Object.keys(PC.windows).length}`,end,88,'650 15px','#7fb0d0');
  text(' metrics',end,88,'500 15px','#a29d95');
  text('↓ Lower is better',1012,88,'500 15px','#a29d95','right');

  panels.forEach(([key,label],i)=>{
    const m=PC.windows[key],rows=ordered(m),max=rows.at(-1)[1],px=i%2*520,py=rowYs[i>>1];
    x.fillStyle='#211f1b';x.fillRect(px,py,520,rowHs[i>>1]);
    text(m.unit,text(label,px+20,py+32,'600 18px','#ece8df')+7,py+32,'500 13px','#a29d95');
    x.strokeStyle='#35322c';x.beginPath();x.moveTo(px+20,py+43.5);x.lineTo(px+500,py+43.5);x.stroke();
    rows.forEach(([k,v],j)=>{
      const cy=py+63+j*25,focus=k==='tazuna',font=focus?'680 15px':'480 15px';
      if(focus){x.fillStyle='#2a2e2d';x.fillRect(px+1,cy-17,518,25);x.fillStyle='#7fb0d0';x.fillRect(px+1,cy-17,3,25)}
      text(PC.names[k],px+20,cy,font,focus?'#ece8df':'#afaa9e');
      x.fillStyle='#302e29';x.fillRect(px+172,cy-8,236,6);
      x.fillStyle=focus?'#7fb0d0':'#686359';x.fillRect(px+172,cy-8,236*v/max,6);
      text(fmt(v),px+500,cy,font,focus?'#a3c8e0':'#a29d95','right');
    });
  });

  x.strokeStyle='#35322c';x.lineWidth=1;
  x.beginPath();x.moveTo(520.5,gridTop);x.lineTo(520.5,gridBottom);x.stroke();
  [...rowYs,gridBottom].forEach(y=>{x.beginPath();x.moveTo(0,y+.5);x.lineTo(W,y+.5);x.stroke()});
  x.strokeStyle='#8c877d';
  [gridTop,gridBottom].forEach(py=>[0,520,1040].forEach(px=>{
    x.beginPath();x.moveTo(px===0?1:px===1040?px-6:px-5,py+.5);x.lineTo(px===0?6:px===1040?px-1:px+5,py+.5);
    x.moveTo(px+.5,py-5);x.lineTo(px+.5,py+5);x.stroke();
  }));
  x.strokeStyle='#423e37';x.strokeRect(.5,.5,W-1,H-1);

  text('6 metrics shown · Windows 11 · AMD Ryzen 9 9955HX3D · Bars scaled per panel · Codex idle: 8 of 10 runs',
       28,gridBottom+38,'480 13.5px','#a29d95');
  text('Tazuna · own loop',W-42,gridBottom+38,'650 13px','#7fb0d0','right');
  x.beginPath();x.arc(W-30,gridBottom+34,3.5,0,Math.PI*2);x.fill();
  savePng(c,'pc090-windows-field.png');
}
"""

DRAW = r"""
os='windows';selected='idle';
(async()=>{
  await document.fonts.load('600 20px Geist');
  await windowsOverview();
  await downloadPng();
  document.body.replaceChildren(...cards.map(([name,url])=>Object.assign(document.createElement('pre'),{id:name,textContent:url})));
})();
"""


def page(metrics):
    html = (HERE / "tazuna-0424.html").read_text(encoding="utf-8")

    def swap(old, new):
        nonlocal html
        assert html.count(old) == 1, (html.count(old), old)
        html = html.replace(old, new)

    swap("function savePng(canvas,filename){", "const cards=[];\nfunction savePng(canvas,filename){\n"
         "  cards.push([filename,canvas.toDataURL('image/png')]);return;")
    swap("TAZUNA   /   V0.4.24   /   DEC 18–19, 2026", "TAZUNA   /   V0.9.0   /   DEC 23, 2026")
    swap("Source: github.com/suwandre/tazuna · v0.4.24", "Source: github.com/suwandre/tazuna · v0.9.0")
    swap("savePng(c,`tazuna-pc-${os}-${selected}.png`)", "savePng(c,'pc090-windows.png')")
    swap("const platformLabel=()=>", "const platformLabel=()=>os==='windows'?'Windows 11':")
    swap("const machineLabel=()=>", "const machineLabel=()=>os==='windows'?'AMD Ryzen 9 9955HX3D · 16 cores':")
    data = json.dumps(metrics).replace("<", r"\u003c")
    swap("</body>", f"<script>PC.windows={data};{OVERVIEW}{DRAW}</script>\n</body>")
    return html


def draw(metrics):
    browser = next(filter(None, map(shutil.which, BROWSERS)), None)
    if not browser:
        sys.exit("needs Edge or Chrome")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        source = Path(tmp) / "cards.html"
        source.write_text(page(metrics), encoding="utf-8")
        dom = subprocess.run([browser, "--headless=new", "--disable-gpu", "--no-first-run", f"--user-data-dir={tmp}/profile",
                              "--virtual-time-budget=10000", "--dump-dom", source.as_uri()],
                             capture_output=True, timeout=60).stdout.decode("utf-8")
    cards = re.findall(r'<pre id="(pc090-[\w-]+\.png)">data:image/png;base64,([^<]+)</pre>', dom)
    assert len(cards) == 2, f"the browser drew {len(cards)} of 2 cards"
    for name, data in cards:
        (IMG / name).write_bytes(base64.b64decode(data))
        print(IMG / name)


if __name__ == "__main__":
    found = collect()
    if "--numbers" in sys.argv:
        for key, m in found.items():
            print(key, m["unit"], {k: round(v, 1) for k, v in sorted(m["values"].items(), key=lambda kv: kv[1])})
    else:
        draw(found)
