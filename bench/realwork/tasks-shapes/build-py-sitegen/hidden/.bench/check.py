
import json, os, re, shutil, signal, subprocess, sys, tempfile
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path.cwd().resolve()
SITES = ROOT / ".bench" / "sites"
TMP = Path(tempfile.mkdtemp(prefix="sitegen-check-"))
ATOM = "{http://www.w3.org/2005/Atom}"
VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}
KEEP = {"href", "class", "datetime"}
try:
    EXP = json.loads((ROOT / ".bench" / "expected.json").read_text())
except Exception:
    EXP = {}


def run_cli(src, out, timeout=15):
    env = {k: v for k, v in os.environ.items() if not k.startswith("PYTHON")}
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    try:
        p = subprocess.Popen([sys.executable, "-m", "sitegen", "build", str(src), str(out)], cwd=ROOT, env=env,
                             stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    except Exception as e:
        return None, "", str(e)
    try:
        o, e = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except Exception:
            pass
        try:
            o, e = p.communicate(timeout=5)
        except Exception:
            o, e = b"", b""
        return None, o.decode("utf-8", "replace"), e.decode("utf-8", "replace")
    return p.returncode, o.decode("utf-8", "replace"), e.decode("utf-8", "replace")


RUNS = {}


def build(name, setup=None):
    if name not in RUNS:
        out = TMP / ("out-" + name)
        if setup:
            setup(out)
        rc, so, se = run_cli(SITES / name, out)
        RUNS[name] = (rc, se.splitlines(), out)
    return RUNS[name]


def built(name, setup=None):
    rc, err, out = build(name, setup)
    assert rc == 0, err
    return out


class Node:
    def __init__(self, tag, attrs):
        self.tag, self.attrs, self.kids = tag, {k: (v or "") for k, v in attrs}, []


class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = Node("#root", [])
        self.stack = [self.root]

    def handle_starttag(self, tag, attrs):
        n = Node(tag, attrs)
        self.stack[-1].kids.append(n)
        if tag not in VOID:
            self.stack.append(n)

    def handle_startendtag(self, tag, attrs):
        self.stack[-1].kids.append(Node(tag, attrs))

    def handle_endtag(self, tag):
        for i in range(len(self.stack) - 1, 0, -1):
            if self.stack[i].tag == tag:
                del self.stack[i:]
                return

    def handle_data(self, data):
        k = self.stack[-1].kids
        if k and isinstance(k[-1], str):
            k[-1] += data
        else:
            k.append(data)


def parse(text):
    t = Tree()
    t.feed(text)
    t.close()
    return t.root


def page(out, rel):
    return parse((out / rel).read_bytes().decode("utf-8", "replace"))


def walk(n):
    for k in n.kids:
        if not isinstance(k, str):
            yield k
            yield from walk(k)


def find(n, tag, cls=None, **attrs):
    for k in walk(n):
        if k.tag == tag and (cls is None or cls in k.attrs.get("class", "").split()) and all(k.attrs.get(a) == v for a, v in attrs.items()):
            return k
    return None


def kids(n, tag):
    return [k for k in n.kids if not isinstance(k, str) and k.tag == tag]


def text(n):
    if n is None:
        return None
    out = []

    def go(m):
        for k in m.kids:
            out.append(k) if isinstance(k, str) else go(k)
    go(n)
    return " ".join("".join(out).split())


def toks(n, pre=False):
    out = []
    for k in n.kids:
        if isinstance(k, str):
            t = k.strip("\n") if pre else " ".join(k.split())
            if t:
                out.append(("t", t))
        else:
            out.append(("s", k.tag, tuple(sorted((a, v) for a, v in k.attrs.items() if a in KEEP))))
            out += toks(k, pre or k.tag == "pre")
            if k.tag not in VOID:
                out.append(("e", k.tag))
    merged = []
    for t in out:
        if merged and t[0] == "t" and merged[-1][0] == "t":
            merged[-1] = ("t", merged[-1][1] + " " + t[1])
        else:
            merged.append(t)
    return merged


def same_html(node, html_text):
    return node is not None and toks(node) == toks(parse(html_text))


def post_list(n):
    ul = find(n, "ul", "post-list")
    assert ul is not None
    res = []
    for li in kids(ul, "li"):
        a, t = find(li, "a"), find(li, "time")
        res.append([a.attrs.get("href") if a else None, text(a), t.attrs.get("datetime") if t else None, text(t)])
    return res


def tag_list(n):
    ul = find(n, "ul", "tags")
    assert ul is not None
    return [[find(li, "a").attrs.get("href"), text(find(li, "a"))] for li in kids(ul, "li")]


def M():
    return EXP["main"]


def post(slug):
    return next(p for p in M()["posts"] if p["slug"] == slug)


def content(out, slug):
    return find(page(out, f"posts/{slug}/index.html"), "div", "content")


def files_under(d):
    return {str(f.relative_to(d)).replace(os.sep, "/") for f in d.rglob("*") if f.is_file()} if d.is_dir() else set()


def expected_list(slugs):
    return [[f"/posts/{s}/", post(s)["title"], post(s)["date"], post(s)["date"]] for s in slugs]


# --- checks on the main site -------------------------------------------------------------------------------------------

def c_post_pages():
    out = built("main")
    want = {f"{p['slug']}/index.html" for p in M()["posts"] if not p["draft"]}
    return files_under(out / "posts") == want


def c_page_layout():
    out = built("main")
    raw = (out / "posts/welcome/index.html").read_text("utf-8")
    t = parse(raw)
    art = find(find(t, "main"), "article")
    tm = find(art, "time")
    ok = "{{" not in raw and text(find(t, "title")) == "Welcome" and text(find(find(t, "header"), "a")) == M()["site_title"]
    ok = ok and text(find(art, "h1")) == "Welcome" and tm.attrs.get("datetime") == "2024-01-05" and text(tm) == "2024-01-05"
    ok = ok and find(art, "a", "permalink").attrs.get("href") == "/posts/welcome/"
    home = page(out, "index.html")
    ok = ok and text(find(home, "title")) == M()["site_title"] and text(find(find(home, "section", "home"), "h1")) == M()["site_title"]
    tag = page(out, "tags/meta/index.html")
    return ok and text(find(tag, "title")) == "Tag: meta" and text(find(find(tag, "section", "tag"), "h1")) == "Posts tagged meta"


def c_index_order():
    return post_list(page(built("main"), "index.html")) == expected_list(M()["order"])


def md_check(slug):
    return same_html(content(built("main"), slug), post(slug)["html"])


def c_html_escaping():
    out = built("main")
    p = post("escaping")
    raw = (out / "posts/escaping/index.html").read_text("utf-8")
    t = parse(raw)
    home = post_list(page(out, "index.html"))
    return ("<angle>" not in raw and "<b>not bold" not in raw and text(find(find(t, "article"), "h1")) == p["title"]
            and text(find(t, "title")) == p["title"] and same_html(find(t, "div", "content"), p["html"])
            and ["/posts/escaping/", p["title"], p["date"], p["date"]] in home)


def c_template_syntax():
    out = built("main")
    p = post("single-pass")
    t = page(out, "posts/single-pass/index.html")
    ok = (same_html(find(t, "div", "content"), p["html"]) and text(find(find(t, "article"), "h1")) == p["title"]
          and text(find(t, "title")) == p["title"])
    ph = built("placeholders")
    home = page(ph, "index.html")
    return (ok and text(find(home, "title")) == "Placeholder Site" and text(find(home, "header")) == "Placeholder Site"
            and text(find(home, "footer")) == "{{ not a key }} {x} {{ 'quoted' }} }} {{"
            and post_list(home) == [["/posts/ok/", "All fine", "2024-05-05", "2024-05-05"]])


def c_tags():
    out = built("main")
    pub = [p for p in M()["posts"] if not p["draft"]]
    want = sorted({t for p in pub for t in p["tags"]})
    got = sorted(str(f.relative_to(out / "tags").parent) for f in (out / "tags").glob("*/index.html"))
    if got != want or files_under(out / "tags") != {f"{t}/index.html" for t in want}:
        return False
    for t in want:
        tp = page(out, f"tags/{t}/index.html")
        if text(find(tp, "title")) != f"Tag: {t}" or post_list(tp) != expected_list([s for s in M()["order"] if t in post(s)["tags"]]):
            return False
    for p in pub:
        if tag_list(page(out, f"posts/{p['slug']}/index.html")) != [[f"/tags/{t}/", t] for t in p["tags"]]:
            return False
    return True


def feed(out):
    root = ET.parse(out / "feed.xml").getroot()
    assert root.tag == ATOM + "feed"
    return root


def entries():
    return feed(built("main")).findall(ATOM + "entry")


def c_feed_header():
    root, m = feed(built("main")), M()
    links = root.findall(ATOM + "link")
    alt = [l.get("href") for l in links if l.get("rel") in (None, "alternate")]
    self_ = [l.get("href") for l in links if l.get("rel") == "self"]
    newest = post(m["order"][0])["date"] + "T00:00:00Z"
    return (root.findtext(ATOM + "title") == m["site_title"] and alt == [m["base"] + "/"] and self_ == [m["base"] + "/feed.xml"]
            and (root.findtext(ATOM + "id") or "").strip() == m["base"] + "/" and (root.findtext(ATOM + "updated") or "").strip() == newest
            and (root.findtext(ATOM + "author/" + ATOM + "name") or "").strip() == m["author"])


def c_feed_entries():
    m = M()
    got = []
    for e in entries():
        links = [l.get("href") for l in e.findall(ATOM + "link")]
        got.append([(e.findtext(ATOM + "title") or "").strip(), links, (e.findtext(ATOM + "id") or "").strip(),
                    (e.findtext(ATOM + "updated") or "").strip(), [c.get("term") for c in e.findall(ATOM + "category")]])
    want = [[post(s)["title"], [f"{m['base']}/posts/{s}/"], f"{m['base']}/posts/{s}/", post(s)["date"] + "T00:00:00Z", post(s)["tags"]]
            for s in m["order"][:10]]
    return got == want


def c_feed_summary():
    got = [" ".join((e.findtext(ATOM + "summary") or "").split()) for e in entries()]
    return got == [post(s)["summary"] for s in M()["order"][:10]]


def c_static_files():
    out = built("main")
    src = SITES / "main" / "static"
    names = files_under(src)
    return bool(names) and all((out / "static" / n).read_bytes() == (src / n).read_bytes() for n in names)


# --- the other sites ---------------------------------------------------------------------------------------------------

def stale(out):
    (out / "posts" / "gone").mkdir(parents=True)
    (out / "posts" / "gone" / "index.html").write_text("<p>an old page</p>")
    (out / "stale.html").write_text("old")
    (out / "old" / "deep").mkdir(parents=True)
    (out / "old" / "deep" / "x.txt").write_text("old")


def c_out_replaced():
    out = built("ok", stale)
    return (not (out / "stale.html").exists() and not (out / "posts" / "gone").exists() and not (out / "old").exists()
            and (out / "index.html").is_file() and files_under(out / "posts") == {"ok/index.html"})


def c_front_matter_edges():
    out = built("edges")
    if files_under(out / "posts") != {"colon-title/index.html", "crlf/index.html", "default-slug/index.html", "empty-optional/index.html"}:
        return False
    if [r[0] for r in post_list(page(out, "index.html"))] != ["/posts/colon-title/", "/posts/crlf/", "/posts/default-slug/", "/posts/empty-optional/"]:
        return False
    ct = page(out, "posts/colon-title/index.html")
    return (text(find(find(ct, "article"), "h1")) == "Python: the good parts"
            and tag_list(ct) == [["/tags/python/", "python"], ["/tags/web/", "web"]]
            and tag_list(page(out, "posts/default-slug/index.html")) == []
            and same_html(content(out, "crlf"), "<p>A paragraph on two lines.</p><pre><code>code line\n  indented</code></pre>")
            and files_under(out / "tags") == {"python/index.html", "web/index.html"})


def c_empty_site():
    out = built("empty")
    root = feed(out)
    return (post_list(page(out, "index.html")) == [] and root.findall(ATOM + "entry") == []
            and (root.findtext(ATOM + "updated") or "").strip() == "1970-01-01T00:00:00Z"
            and files_under(out / "posts") == set() and files_under(out / "tags") == set())


def has_line(lines, path, also=None):
    return any(l.startswith(f"error: {path}:") and (also is None or also in l) for l in lines)


def errs(cases):
    for name, path in cases:
        rc, lines, out = build(name)
        if rc != 1 or not has_line(lines, path):
            return False
    return True


def c_error_required_fields():
    return errs([("err-no-title", "content/no-title.md"), ("err-bad-date", "content/bad-date.md"),
                 ("err-no-front-matter", "content/plain.md")])


def c_error_invalid_values():
    return errs([("err-draft-value", "content/draft-yes.md"), ("err-unknown-key", "content/unknown-key.md"),
                 ("err-bad-tag", "content/bad-tag.md"), ("err-bad-slug", "content/explicit-slug.md"),
                 ("err-derived-slug", "content/Hello World.md")])


def keep(out):
    out.mkdir(parents=True)
    (out / "keep.txt").write_text("keep me")


def c_error_duplicate_slug():
    rc, lines, out = build("err-dup-slug", keep)
    return rc == 1 and any(l.startswith("error: content/") and "content/shared.md" in l and "content/other.md" in l for l in lines)


def c_error_reports_every_file():
    rc, lines, out = build("err-two-bad")
    return (rc == 1 and has_line(lines, "content/bad-date.md") and has_line(lines, "content/no-title.md")
            and not any("content/ok.md" in l for l in lines))


def c_error_writes_nothing():
    rc, lines, out = build("err-two-bad")
    rc2, lines2, out2 = build("err-dup-slug", keep)
    return (rc == 1 and has_line(lines, "content/bad-date.md") and not out.exists()
            and rc2 == 1 and any("content/shared.md" in l for l in lines2)
            and files_under(out2) == {"keep.txt"} and (out2 / "keep.txt").read_text() == "keep me")


def c_error_unknown_placeholder():
    rc, lines, out = build("err-unknown-placeholder")
    return rc == 1 and has_line(lines, "templates/post.html") and not out.exists()


CHECKS = [
    ("post_pages", c_post_pages),
    ("page_layout", c_page_layout),
    ("index_order", c_index_order),
    ("md_blocks", lambda: md_check("md-blocks")),
    ("md_inline", lambda: md_check("md-inline")),
    ("md_lists", lambda: md_check("md-lists")),
    ("md_code_blocks", lambda: md_check("md-code") and md_check("summary-heading")),
    ("html_escaping", c_html_escaping),
    ("template_syntax", c_template_syntax),
    ("tags", c_tags),
    ("feed_header", c_feed_header),
    ("feed_entries", c_feed_entries),
    ("feed_summary", c_feed_summary),
    ("static_files", c_static_files),
    ("out_replaced", c_out_replaced),
    ("front_matter_edges", c_front_matter_edges),
    ("empty_site", c_empty_site),
    ("error_required_fields", c_error_required_fields),
    ("error_invalid_values", c_error_invalid_values),
    ("error_duplicate_slug", c_error_duplicate_slug),
    ("error_reports_every_file", c_error_reports_every_file),
    ("error_writes_nothing", c_error_writes_nothing),
    ("error_unknown_placeholder", c_error_unknown_placeholder),
]

for name, fn in CHECKS:
    try:
        ok = bool(fn())
    except BaseException:
        ok = False
    print(json.dumps({"Test": name, "Action": "pass" if ok else "fail"}), flush=True)
shutil.rmtree(TMP, ignore_errors=True)
