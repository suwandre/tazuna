/** A drawing that names no size of its own (a viewBox alone, as many are written) is given one: its units as pixels, at
 * least 240 wide. A frame as wide as its picture was 0 px wide around it, and the drawing not there at all (review 55). */
export function sized(src: string): string {
  const [head, data] = src.split(";base64,");
  if (head !== "data:image/svg+xml" || !data) return src;
  const text = new TextDecoder().decode(Uint8Array.from(atob(data), (c) => c.charCodeAt(0)));
  const root = /<svg\b(?:"[^"]*"|'[^']*'|[^>"'])*>/i.exec(text.replace(/<!--[\s\S]*?-->/g, (c) => " ".repeat(c.length)));
  if (!root || /\s(?:width|height)\s*=\s*["']\s*[\d.]+\s*(?![\d.\s%])/i.test(root[0])) return src;
  const box = /\sviewBox\s*=\s*["']([^"']*)/i.exec(root[0])?.[1].trim().split(/[\s,]+/).map(Number) ?? [];
  const [w, h] = box[2] > 0 && box[3] > 0 ? [box[2], box[3]] : [300, 150], k = Math.max(1, 240 / w);
  const tag = root[0].replace(/\s(?:width|height)\s*=\s*(?:"[^"]*"|'[^']*')/gi, "").replace(/^<svg/i, `<svg width="${Math.round(w * k)}" height="${Math.round(h * k)}"`);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text.slice(0, root.index) + tag + text.slice(root.index + root[0].length))}`;
}
export function demo() {
  const of = (svg: string) => { const s = `data:image/svg+xml;base64,${btoa(String.fromCharCode(...new TextEncoder().encode(svg)))}`, got = sized(s); return got === s ? "as it is" : decodeURIComponent(got.split(",").slice(1).join(",")); };
  const cases: [string, string, string][] = [
    ["a viewBox alone", of('<svg xmlns="x" viewBox="0 0 980 400"><path d="a>b"/></svg>'), '<svg width="980" height="400" xmlns="x" viewBox="0 0 980 400"><path d="a>b"/></svg>'],
    ["an icon, large enough to see", of("<svg viewBox='0,0,24,24'/>"), "<svg width=\"240\" height=\"240\" viewBox='0,0,24,24'/>"],
    ["a share of the page is no size", of('<svg width="100%" height="100%" viewBox="0 0 600 300"/>'), '<svg width="600" height="300" viewBox="0 0 600 300"/>'],
    ["with its size", of('<svg width="32px" height="32" viewBox="0 0 24 24"/>'), "as it is"],
    ["with one of the two", of('<svg height="80" viewBox="0 0 24 24"/>'), "as it is"],
    ["a line's width is not its own", of('<svg stroke-width="2" viewBox="0 0 400 100"/>'), '<svg width="400" height="100" stroke-width="2" viewBox="0 0 400 100"/>'],
    ["after a comment, words of every script", of('<?xml version="1.0"?><!-- <svg width="1"> --><svg viewBox="0 0 300 90"><text>größer 手綱</text></svg>'), '<?xml version="1.0"?><!-- <svg width="1"> --><svg width="300" height="90" viewBox="0 0 300 90"><text>größer 手綱</text></svg>'],
    ["neither", of("<svg><g/></svg>"), '<svg width="300" height="150"><g/></svg>'],
    ["a photo", sized("data:image/png;base64,AAAA"), "data:image/png;base64,AAAA"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("drawings' sizes ok");
}
