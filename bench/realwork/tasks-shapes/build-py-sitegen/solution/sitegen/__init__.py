"""sitegen: builds a static blog from Markdown posts (see SPEC.md)."""
import html
import json
import re
import shutil
import sys
from datetime import date
from pathlib import Path
from xml.sax.saxutils import escape as xml_escape

KEYS = ("title", "date", "tags", "draft", "slug")
SLUG = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
TAG = re.compile(r"[a-z0-9-]+")
DATE = re.compile(r"\d{4}-\d{2}-\d{2}")
PLACEHOLDER = re.compile(r"\{\{[ \t]*([a-z_]+)[ \t]*\}\}")
TEMPLATES = {
    "base.html": {"site_title", "title", "body"},
    "post.html": {"site_title", "title", "date", "slug", "tags", "content"},
    "index.html": {"site_title", "posts"},
    "tag.html": {"site_title", "tag", "posts"},
}
CODE = re.compile(r"`([^`]+)`")
LINK = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")
STRONG = re.compile(r"\*\*(\S(?:.*?\S)?)\*\*")
EM = re.compile(r"\*(\S(?:.*?\S)?)\*")
HEADING = re.compile(r"(#{1,6}) (.*)")
ITEM = re.compile(r"[-*] (.*)")


class Invalid(Exception):
    pass


def esc(s):
    return html.escape(s, quote=True)


def split_lines(text):
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    return [l[:-1] if l.endswith("\r") else l for l in lines]


# --- Markdown ---

def emphasis(s):
    s = STRONG.sub(lambda m: f"<strong>{m[1]}</strong>", s)
    return EM.sub(lambda m: f"<em>{m[1]}</em>", s)


def links(s):
    s, out, pos = esc(s), [], 0
    for m in LINK.finditer(s):
        out.append(emphasis(s[pos:m.start()]))
        out.append(f'<a href="{m[2]}">{emphasis(m[1])}</a>')
        pos = m.end()
    out.append(emphasis(s[pos:]))
    return "".join(out)


def inline(s):
    out, pos = [], 0
    for m in CODE.finditer(s):
        out.append(links(s[pos:m.start()]))
        out.append(f"<code>{esc(m[1])}</code>")
        pos = m.end()
    out.append(links(s[pos:]))
    return "".join(out)


def plain(rendered):
    return html.unescape(re.sub(r"<[^>]+>", "", rendered))


def markdown(lines):
    """Returns (html, the first paragraph's plain text)."""
    blocks, para, items, first = [], [], [], [None]

    def end_para():
        if para:
            rendered = inline(" ".join(para))
            if first[0] is None:
                first[0] = plain(rendered)
            blocks.append(f"<p>{rendered}</p>")
            para.clear()

    def end_list():
        if items:
            blocks.append("<ul>\n" + "\n".join(f"<li>{inline(t)}</li>" for t in items) + "\n</ul>")
            items.clear()

    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("```"):
            end_para()
            end_list()
            lang, code = line[3:].strip(), []
            i += 1
            while i < len(lines) and lines[i].rstrip() != "```":
                code.append(lines[i])
                i += 1
            cls = f' class="language-{esc(lang)}"' if lang else ""
            blocks.append(f"<pre><code{cls}>{esc(chr(10).join(code))}</code></pre>")
        elif not line.strip():
            end_para()
            end_list()
        elif h := HEADING.fullmatch(line):
            end_para()
            end_list()
            n = len(h[1])
            blocks.append(f"<h{n}>{inline(h[2].strip())}</h{n}>")
        elif m := ITEM.match(line):
            end_para()
            items.append(m[1].strip())
        else:
            end_list()
            para.append(line.strip())
        i += 1
    end_para()
    end_list()
    return "\n".join(blocks), first[0] or ""


# --- reading the site ---

class Post:
    pass


def read_post(path):
    try:
        text = path.read_bytes().decode("utf-8")
    except UnicodeDecodeError:
        raise Invalid("not UTF-8")
    lines = split_lines(text)
    if not lines or lines[0].rstrip() != "---":
        raise Invalid("no front matter: the first line must be ---")
    end = next((i for i in range(1, len(lines)) if lines[i].rstrip() == "---"), None)
    if end is None:
        raise Invalid("the front matter is not closed by a --- line")
    meta = {}
    for line in lines[1:end]:
        if not line.strip():
            continue
        if ":" not in line:
            raise Invalid(f"front matter line without a colon: {line.strip()!r}")
        k, v = (x.strip() for x in line.split(":", 1))
        if k not in KEYS:
            raise Invalid(f"unknown front matter key {k!r}")
        if k in meta:
            raise Invalid(f"front matter key {k!r} is given twice")
        meta[k] = v
    p = Post()
    p.file = path.name
    p.title = meta.get("title", "")
    if not p.title:
        raise Invalid("title is missing")
    d = meta.get("date", "")
    if not d:
        raise Invalid("date is missing")
    try:
        if not DATE.fullmatch(d):
            raise ValueError
        p.date = date.fromisoformat(d).isoformat()
    except ValueError:
        raise Invalid(f"date {d!r} is not a YYYY-MM-DD calendar date")
    p.tags = []
    for t in meta.get("tags", "").split(","):
        t = t.strip().lower()
        if not t or t in p.tags:
            continue
        if not TAG.fullmatch(t):
            raise Invalid(f"tag {t!r} may only hold a-z, 0-9 and -")
        p.tags.append(t)
    draft = meta.get("draft") or "false"
    if draft not in ("true", "false"):
        raise Invalid(f"draft must be true or false, not {draft!r}")
    p.draft = draft == "true"
    p.slug = meta.get("slug") or path.name[:-3]
    if not SLUG.fullmatch(p.slug):
        raise Invalid(f"slug {p.slug!r} must be lowercase words joined by hyphens")
    p.html, p.summary = markdown(lines[end + 1:])
    return p


def read_site(src, errors):
    try:
        site = json.loads((src / "site.json").read_text(encoding="utf-8"))
        if not all(isinstance(site.get(k), str) for k in ("title", "base_url", "author")):
            raise ValueError("title, base_url and author must be strings")
        site["base_url"] = site["base_url"].rstrip("/")
        return site
    except (OSError, ValueError) as e:
        errors.append(f"error: site.json: {e}")
        return None


def read_templates(src, errors):
    out = {}
    for name, keys in TEMPLATES.items():
        try:
            text = (src / "templates" / name).read_text(encoding="utf-8")
        except OSError:
            errors.append(f"error: templates/{name}: missing")
            continue
        for k in sorted({m[1] for m in PLACEHOLDER.finditer(text)} - keys):
            errors.append(f'error: templates/{name}: unknown placeholder "{k}"')
        out[name] = text
    return out


def fill(template, values):
    return PLACEHOLDER.sub(lambda m: values[m[1]], template)


# --- writing ---

def post_list(posts):
    if not posts:
        return '<ul class="post-list"></ul>'
    return '<ul class="post-list">\n' + "".join(
        f'<li><a href="/posts/{p.slug}/">{esc(p.title)}</a> <time datetime="{p.date}">{p.date}</time></li>\n' for p in posts) + "</ul>"


def tag_list(tags):
    return '<ul class="tags">' + "".join(f'<li><a href="/tags/{t}/">{esc(t)}</a></li>' for t in tags) + "</ul>"


def feed(site, posts):
    b = site["base_url"]
    a = lambda s: xml_escape(s, {'"': "&quot;"})
    updated = f"{posts[0].date}T00:00:00Z" if posts else "1970-01-01T00:00:00Z"
    out = ['<?xml version="1.0" encoding="utf-8"?>', '<feed xmlns="http://www.w3.org/2005/Atom">',
           f"  <title>{xml_escape(site['title'])}</title>", f'  <link href="{a(b)}/"/>',
           f'  <link rel="self" href="{a(b)}/feed.xml"/>', f"  <id>{xml_escape(b)}/</id>", f"  <updated>{updated}</updated>",
           f"  <author><name>{xml_escape(site['author'])}</name></author>"]
    for p in posts[:10]:
        url = f"{b}/posts/{p.slug}/"
        out += ["  <entry>", f"    <title>{xml_escape(p.title)}</title>", f'    <link href="{a(url)}"/>',
                f"    <id>{xml_escape(url)}</id>", f"    <updated>{p.date}T00:00:00Z</updated>"]
        out += [f'    <category term="{a(t)}"/>' for t in p.tags]
        out += [f"    <summary>{xml_escape(p.summary)}</summary>", "  </entry>"]
    out.append("</feed>")
    return "\n".join(out) + "\n"


def build(src, out):
    errors = []
    site = read_site(src, errors)
    templates = read_templates(src, errors)
    posts = []
    files = sorted((p for p in (src / "content").glob("*.md") if p.is_file()), key=lambda p: p.name) if (src / "content").is_dir() else []
    for path in files:
        try:
            posts.append(read_post(path))
        except Invalid as e:
            errors.append(f"error: content/{path.name}: {e}")
    seen = {}
    for p in posts:
        if p.slug in seen:
            errors.append(f'error: content/{p.file}: slug "{p.slug}" is already used by content/{seen[p.slug]}')
        else:
            seen[p.slug] = p.file
    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        return 1

    pub = sorted((p for p in posts if not p.draft), key=lambda p: p.slug)
    pub.sort(key=lambda p: p.date, reverse=True)
    st = esc(site["title"])

    def page(title, name, values):
        body = fill(templates[name], {"site_title": st, **values})
        return fill(templates["base.html"], {"site_title": st, "title": esc(title), "body": body})

    if out.is_dir():
        shutil.rmtree(out)
    elif out.exists():
        out.unlink()
    out.mkdir(parents=True)

    def write(rel, text):
        f = out / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")

    write("index.html", page(site["title"], "index.html", {"posts": post_list(pub)}))
    for p in pub:
        write(f"posts/{p.slug}/index.html", page(p.title, "post.html", {
            "title": esc(p.title), "date": p.date, "slug": p.slug, "tags": tag_list(p.tags), "content": p.html}))
    for t in sorted({t for p in pub for t in p.tags}):
        write(f"tags/{t}/index.html", page(f"Tag: {t}", "tag.html", {"tag": esc(t), "posts": post_list([p for p in pub if t in p.tags])}))
    write("feed.xml", feed(site, pub))
    if (src / "static").is_dir():
        shutil.copytree(src / "static", out / "static")
    return 0


def main(argv):
    if len(argv) != 3 or argv[0] != "build":
        print("usage: python3 -m sitegen build SRC OUT", file=sys.stderr)
        return 2
    return build(Path(argv[1]), Path(argv[2]))
