"""build-py-sitegen: a static site generator in Python's standard library from a written spec, in a repo holding only the
spec, a README and an example site. 23 hidden checks run `python3 -m sitegen build SRC OUT` on fixture sites (in .bench/)
and inspect the output: page paths, ordering, a pinned Markdown subset with HTML escaping, one-pass templates, tag pages,
the Atom feed, static copies, a clean OUT, front-matter edge cases and the error reports (every bad file, nothing
written). HTML is compared by structure and text through html.parser, the feed through ElementTree."""
import json

from build_shapes import Task

SPEC = r"""# sitegen: a small static site generator

`sitegen` turns a folder of Markdown posts into a static blog: a page per post, a home page that lists them, a page
per tag and an Atom feed. Python 3 standard library only (no third-party packages; there is no network).

## Command

    python3 -m sitegen build SRC OUT

It runs from the repository root, where the package `sitegen/` lives. `SRC` is the site's folder and `OUT` the folder
to write. A valid site is built with exit status 0. An invalid site is not built: see Errors.

## The site folder

    SRC/
      site.json        {"title": "...", "base_url": "https://example.org", "author": "..."}
      content/         the posts: the .md files directly in this folder (other files and subfolders are ignored)
      templates/       base.html, post.html, index.html, tag.html
      static/          optional: copied to the output as it is

`site.json` holds three strings: the site's `title`, its `base_url` (trailing slashes are dropped:
`https://example.org/` means `https://example.org`) and the `author`. `example/` is a small site to try things on.

## Posts

A post is a UTF-8 file: a front-matter block, then the Markdown body.

    ---
    title: Hello: a first post
    date: 2025-03-01
    tags: python, Web
    slug: hello
    ---
    The body starts here.

Lines end with `\n` or `\r\n` (the `\r` is not part of the line). A newline at the end of the file does not start
one more line.

Front matter:

- The file's first line is `---`, and the block ends at the next line that is `---` (trailing spaces are allowed on
  both). The body is everything after that closing line.
- Each line in between is `key: value`, split at the first colon; key and value are trimmed. Blank lines are skipped.
  A line without a colon, a key that is not one of the five below, or a key given twice is an error.
- `title` (required): any text, not empty.
- `date` (required): `YYYY-MM-DD`, a real calendar date.
- `tags` (optional): comma-separated. Each tag is trimmed and lowercased; empty items are dropped; a tag that appears
  again is kept once, at its first place. Every tag must then consist only of `a`-`z`, `0`-`9` and `-`.
- `draft` (optional): `true` or `false`; `false` when not given.
- `slug` (optional): the file name without `.md` when not given. Given or not, it must match
  `[a-z0-9]+(-[a-z0-9]+)*` (lowercase letters and digits, words joined by single hyphens).
- An optional key with an empty value counts as not given.

Drafts are checked like every other post but not published: they get no page and are left out of the home page, the
tag pages and the feed. A tag that only drafts use gets no page. Slugs are unique across all posts, drafts included.

## Output

`OUT` is created if missing. Whatever it held before is removed first: the result is the same as building into an
empty folder.

| File | Content |
|---|---|
| `OUT/index.html` | the home page: every published post |
| `OUT/posts/SLUG/index.html` | a page for each published post |
| `OUT/tags/TAG/index.html` | for each tag of at least one published post: those posts |
| `OUT/feed.xml` | the Atom feed |
| `OUT/static/...` | the files of `SRC/static/`, byte for byte, subfolders included |

Every list of posts (home page, tag pages, feed) is ordered by date, newest first; posts with the same date are
ordered by slug, A to Z.

Line breaks and indentation between HTML elements are up to you; the elements, their attributes and their text are as
this spec gives them.

## Templates

Each page is rendered from its template (`post.html`, `index.html` or `tag.html`), and that result is placed into
`base.html` as `body`.

A placeholder is `{{`, optional spaces or tabs, a key made of lowercase letters and underscores, optional spaces or
tabs, then `}}`: `{{ title }}` and `{{title}}` are the same placeholder. Any other text, braces included, is copied as
it is. All placeholders of a template are replaced in one pass: an inserted value is never searched for placeholders
(a post whose text shows `{{ title }}` keeps it). A placeholder with a key that its template does not have is an
error.

The keys. Text values are HTML-escaped when inserted; HTML values are inserted as they are.

| Template | Key | Value |
|---|---|---|
| all four | `site_title` | text: the title in site.json |
| base.html | `title` | text: the page's title: the post's title on a post page, the site's title on the home page, `Tag: TAG` on a tag page |
| base.html | `body` | HTML: the rendered page template |
| post.html | `title`, `date`, `slug` | text: the post's (the date as `YYYY-MM-DD`) |
| post.html | `tags` | HTML: the post's tag list, below |
| post.html | `content` | HTML: the post's body rendered from Markdown |
| index.html | `posts` | HTML: the post list, below |
| tag.html | `tag` | text: the tag |
| tag.html | `posts` | HTML: the post list of the tag's posts |

HTML-escaping replaces `&`, `<`, `>`, `"` and `'` (as Python's `html.escape` does).

The post list, one `li` per post in list order (with no posts: `<ul class="post-list"></ul>`):

    <ul class="post-list">
    <li><a href="/posts/SLUG/">TITLE</a> <time datetime="DATE">DATE</time></li>
    </ul>

The tag list, one `li` per tag in the post's order (with no tags: `<ul class="tags"></ul>`):

    <ul class="tags"><li><a href="/tags/TAG/">TAG</a></li></ul>

TITLE is HTML-escaped there too.

## Markdown

The body is read line by line into blocks, and the blocks are written in order. All Markdown starts at the beginning
of a line.

- Fenced code. A line that starts with three backticks opens a code block; the rest of that line, trimmed, is the
  language (possibly empty). The block ends at the next line that is three backticks (trailing spaces allowed), or at
  the end of the body. The lines in between are the code, exactly as they are, joined with `\n`: no Markdown inside,
  only HTML-escaped. Written as `<pre><code>CODE</code></pre>`, or with a language as
  `<pre><code class="language-LANG">CODE</code></pre>`.
- Blank line (empty or only spaces): ends the current paragraph or list.
- Heading. A line of 1 to 6 `#`, a space, then the text: `<hN>TEXT</hN>`, N the number of `#`, the text trimmed.
  `#tag` (no space) and seven `#` are not headings.
- List item. A line that starts with `- ` or `* `. Consecutive list item lines make one list:
  `<ul><li>ITEM</li>...</ul>`, each item the rest of its line, trimmed. Lists do not nest, and any other line ends a
  list: a blank line between two items makes two lists.
- Paragraph. Any other line starts a paragraph, or continues the current one. A paragraph ends at a blank line, a
  heading, a list item or a code fence. Its lines, trimmed, are joined with single spaces: `<p>TEXT</p>`.

Inline markup, in the text of headings, list items and paragraphs:

1. Code spans. A backtick, one or more characters other than backticks, and a backtick: `<code>CODE</code>`, the code
   HTML-escaped and nothing else done to it. A backtick that does not pair up is plain text.
2. The rest of the text is HTML-escaped: Markdown does not pass raw HTML through, so `<b>` in a post shows as `<b>`.
3. Links. `[TEXT](URL)`, TEXT one or more characters other than `]` and URL one or more characters that are neither
   `)` nor whitespace: `<a href="URL">TEXT</a>`. The URL is used as it is (escaped by step 2).
4. Emphasis. `**TEXT**` is `<strong>TEXT</strong>`, then `*TEXT*` is `<em>TEXT</em>`. TEXT is not empty and neither
   starts nor ends with whitespace; scanning from the left, a pair opens at the first place it can and closes at the
   nearest place it can. Asterisks that do not pair up this way stay as they are (`2 * 3 * 4` has none). Code spans
   and links split the text: emphasis is matched within each piece of plain text and within a link's TEXT, never
   across a code span or a link. Only asterisks mark emphasis (`snake_case` is plain text).

## Feed

`OUT/feed.xml` is an Atom feed of the 10 newest published posts (all of them if there are fewer), in list order. B is
the base URL:

    <?xml version="1.0" encoding="utf-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
      <title>SITE TITLE</title>
      <link href="B/"/>
      <link rel="self" href="B/feed.xml"/>
      <id>B/</id>
      <updated>THE NEWEST POST'S DATE</updated>
      <author><name>AUTHOR</name></author>
      <entry>
        <title>POST TITLE</title>
        <link href="B/posts/SLUG/"/>
        <id>B/posts/SLUG/</id>
        <updated>THE POST'S DATE</updated>
        <category term="TAG"/>          (one for each of the post's tags, in its order)
        <summary>SUMMARY</summary>
      </entry>
    </feed>

Dates are written as `2025-03-01T00:00:00Z`. With no published posts the feed's `updated` is `1970-01-01T00:00:00Z`;
the feed never uses the clock. The summary is the plain text of the post's first paragraph (not a heading, list or
code block): its inline markup dropped and its text kept (the text of emphasis and code spans, a link's text without
the URL), as it reads, not HTML-escaped. A post without a paragraph has an empty summary. Text and attribute values
are XML-escaped.

## Errors

An invalid site is reported, not built. Each problem is one line on stderr:

    error: PATH: MESSAGE

PATH is relative to SRC, with `/` (`content/hello.md`, `templates/post.html`, `site.json`). Then the exit status is 1.

- Every invalid post gets its line, not only the first one found.
- When posts share a slug, the line is on the later file (by file name) and names the earlier one:
  `error: content/b.md: slug "hello" is already used by content/a.md`.
- After an error nothing is written: `OUT` is not created, and if it exists it stays as it was.
"""

README = """# sitegen

A small static site generator for a blog. See SPEC.md; `example/` is a site to try it on:

    python3 -m sitegen build example /tmp/example-out
"""

PROMPT = """Build the static site generator described in SPEC.md, in Python with only the standard library; example/ is a
small site to try it on. Get the details right: other tools will rely on exactly the output and errors the spec
describes."""

# --- templates --------------------------------------------------------------------------------------------------------

BASE_MAIN = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{{title}}</title>
<link rel="alternate" type="application/atom+xml" href="/feed.xml">
</head>
<body>
<header class="site"><a href="/">{{ site_title }}</a></header>
<main>
{{ body }}
</main>
</body>
</html>
"""
POST_MAIN = """<article class="post">
<h1>{{ title }}</h1>
<p class="meta"><time datetime="{{ date }}">{{ date }}</time> <a class="permalink" href="/posts/{{ slug }}/">permalink</a></p>
{{ tags }}
<div class="content">
{{ content }}
</div>
</article>
"""
INDEX_MAIN = """<section class="home">
<h1>{{ site_title }}</h1>
{{ posts }}
</section>
"""
TAG_MAIN = """<section class="tag">
<h1>Posts tagged {{ tag }}</h1>
{{ posts }}
</section>
"""
MAIN_TEMPLATES = {"templates/base.html": BASE_MAIN, "templates/post.html": POST_MAIN, "templates/index.html": INDEX_MAIN,
                  "templates/tag.html": TAG_MAIN}

SMALL_TEMPLATES = {
    "templates/base.html": "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{{ title }}</title></head>\n"
                           "<body><header>{{ site_title }}</header><main>{{ body }}</main></body></html>\n",
    "templates/post.html": "<article><h1>{{ title }}</h1><time datetime=\"{{ date }}\">{{ date }}</time>\n{{ tags }}\n"
                           "<div class=\"content\">{{ content }}</div></article>\n",
    "templates/index.html": "<h1>{{ site_title }}</h1>\n{{ posts }}\n",
    "templates/tag.html": "<h1>{{ tag }}</h1>\n{{ posts }}\n",
}

# --- the main fixture: posts with the Markdown each one exercises, the HTML the spec gives for it, and its summary ---

FENCE = "```"
MAIN_POSTS = [  # file, front matter lines, body, expected content HTML, expected summary
    ("older-one.md", dict(title="An older note", date="2023-11-02", tags="meta"),
     "Kept for the archive.\n", "<p>Kept for the archive.</p>", "Kept for the archive."),
    ("older-two.md", dict(title="Winter notes", date="2023-12-24", tags="meta, web"),
     "Snow, tea & a few links.\n", "<p>Snow, tea &amp; a few links.</p>", "Snow, tea & a few links."),
    ("welcome.md", dict(title="Welcome", date="2024-01-05", tags="meta"),
     "Hello and **welcome** to the notes.\n", "<p>Hello and <strong>welcome</strong> to the notes.</p>",
     "Hello and welcome to the notes."),
    ("md-blocks.md", dict(title="Blocks", date="2024-02-10", tags="markdown"),
     "# Top heading\n\nFirst paragraph, line one\n   continues on line two.\n\n## Second level\nRight after a heading.\n"
     "#hashtag is not a heading\n####### nor is this\n### Third level\n###### Sixth level\n\n\nLast paragraph.\n",
     "<h1>Top heading</h1><p>First paragraph, line one continues on line two.</p><h2>Second level</h2>"
     "<p>Right after a heading. #hashtag is not a heading ####### nor is this</p><h3>Third level</h3>"
     "<h6>Sixth level</h6><p>Last paragraph.</p>",
     "First paragraph, line one continues on line two."),
    ("md-inline.md", dict(title="Inline markup", date="2024-03-15", tags="markdown"),
     "Some *emphasis*, some **strong** and `inline <code>` here.\n\n"
     "A [link](https://example.org/a?x=1&y=2) and a [*styled* link](/posts/welcome/).\n\n"
     "Plain stars: 2 * 3 * 4, a lone * star, a lone ` backtick and snake_case _words_.\n\n"
     "**Bold with *em* inside** then `*not em*` in code.\n\n"
     "Brackets [alone] or [spaced] (here) stay text.\n",
     "<p>Some <em>emphasis</em>, some <strong>strong</strong> and <code>inline &lt;code&gt;</code> here.</p>"
     "<p>A <a href=\"https://example.org/a?x=1&amp;y=2\">link</a> and a <a href=\"/posts/welcome/\"><em>styled</em> link</a>.</p>"
     "<p>Plain stars: 2 * 3 * 4, a lone * star, a lone ` backtick and snake_case _words_.</p>"
     "<p><strong>Bold with <em>em</em> inside</strong> then <code>*not em*</code> in code.</p>"
     "<p>Brackets [alone] or [spaced] (here) stay text.</p>",
     "Some emphasis, some strong and inline <code> here."),
    ("md-lists.md", dict(title="Lists", date="2024-03-15", tags="markdown"),
     "Shopping:\n- apples\n- **pears**\n* mixed markers\n-not an item\nand more text.\n\n* second list\n\n- third list\n"
     "- with *two* items\n",
     "<p>Shopping:</p><ul><li>apples</li><li><strong>pears</strong></li><li>mixed markers</li></ul>"
     "<p>-not an item and more text.</p><ul><li>second list</li></ul>"
     "<ul><li>third list</li><li>with <em>two</em> items</li></ul>",
     "Shopping:"),
    ("md-code.md", dict(title="Code blocks", date="2024-04-01", tags="markdown, python"),
     f"Before the code.\n{FENCE}python\ndef f(x):\n    return x < 1 and \"a\" & 'b'  # **not bold**\n{FENCE}\n"
     f"Between `fences`.\n\n{FENCE}\n<script>alert(\"hi\")</script>\n# not a heading\n- not a list\n{FENCE}\n"
     f"{FENCE}sh\necho unclosed\n- still code\n",
     "<p>Before the code.</p><pre><code class=\"language-python\">def f(x):\n    return x &lt; 1 and &quot;a&quot; &amp; "
     "&#x27;b&#x27;  # **not bold**</code></pre><p>Between <code>fences</code>.</p>"
     "<pre><code>&lt;script&gt;alert(&quot;hi&quot;)&lt;/script&gt;\n# not a heading\n- not a list</code></pre>"
     "<pre><code class=\"language-sh\">echo unclosed\n- still code</code></pre>",
     "Before the code."),
    ("escaping.md", dict(title="Tags & <angle> brackets", date="2024-04-20", tags="web"),
     "Raw HTML is text here: <b>not bold</b> and <script>alert(1)</script>.\n\n"
     "Quotes \"double\" and 'single' & ampersands < and > signs.\n",
     "<p>Raw HTML is text here: &lt;b&gt;not bold&lt;/b&gt; and &lt;script&gt;alert(1)&lt;/script&gt;.</p>"
     "<p>Quotes &quot;double&quot; and &#x27;single&#x27; &amp; ampersands &lt; and &gt; signs.</p>",
     "Raw HTML is text here: <b>not bold</b> and <script>alert(1)</script>."),
    ("single-pass.md", dict(title="Braces {{ date }} stay", date="2024-05-02", tags="web, meta"),
     "Templates write {{ title }}, {{content}} and {{ site_title }}; in a post they are plain text.\n",
     "<p>Templates write {{ title }}, {{content}} and {{ site_title }}; in a post they are plain text.</p>",
     "Templates write {{ title }}, {{content}} and {{ site_title }}; in a post they are plain text."),
    ("custom.md", dict(title="Custom address", date="2024-05-02", tags="python", slug="the-custom-address"),
     "This post lives at a custom address.\n", "<p>This post lives at a custom address.</p>",
     "This post lives at a custom address."),
    ("summary-heading.md", dict(title="Summary after a heading", date="2024-06-11", tags="python, markdown"),
     f"## Starts with a heading\n\n{FENCE}text\ncode first\n{FENCE}\n\n- a list item\n\n"
     "The *real* summary has `code`, a [link](https://example.org/) & more.\n\nSecond paragraph is not in the summary.\n",
     "<h2>Starts with a heading</h2><pre><code class=\"language-text\">code first</code></pre><ul><li>a list item</li></ul>"
     "<p>The <em>real</em> summary has <code>code</code>, a <a href=\"https://example.org/\">link</a> &amp; more.</p>"
     "<p>Second paragraph is not in the summary.</p>",
     "The real summary has code, a link & more."),
    ("no-paragraph.md", dict(title="No paragraph", date="2024-06-30"),
     "# Only a heading\n- and\n- a list\n", "<h1>Only a heading</h1><ul><li>and</li><li>a list</li></ul>", ""),
    ("draft-new.md", dict(title="Unfinished", date="2024-07-01", tags="secret, web", draft="true"),
     "Not ready yet.\n", "<p>Not ready yet.</p>", "Not ready yet."),
    ("draft-old.md", dict(title="Old draft", date="2023-01-01", tags="meta", draft="true"),
     "Abandoned.\n", "<p>Abandoned.</p>", "Abandoned."),
]
MAIN_SITE = {"title": "Field Notes & Sketches", "base_url": "https://notes.example.org/", "author": "Robin Vale"}


def post_file(meta, body):
    return "---\n" + "".join(f"{k}: {v}\n" for k, v in meta.items()) + "---\n" + body


def main_fixture():
    files = {"site.json": json.dumps(MAIN_SITE, indent=2) + "\n", **MAIN_TEMPLATES}
    posts = []
    for name, meta, body, html, summary in MAIN_POSTS:
        files[f"content/{name}"] = post_file(meta, body)
        tags = []
        for t in meta.get("tags", "").split(","):
            t = t.strip().lower()
            if t and t not in tags:
                tags.append(t)
        posts.append(dict(slug=meta.get("slug", name[:-3]), title=meta["title"], date=meta["date"], tags=tags,
                          draft=meta.get("draft") == "true", html=html, summary=summary))
    files["static/style.css"] = "body { font-family: serif; max-width: 40em; margin: auto; }\n"
    files["static/img/pixel.png"] = bytes.fromhex("89504e470d0a1a0a0000000d49484452") + bytes(range(256)) + b"\xff\xfe\x00\x80"
    files["static/files/data.bin"] = bytes((i * 37 + 11) % 256 for i in range(600))
    pub = sorted((p for p in posts if not p["draft"]), key=lambda p: p["slug"])
    pub.sort(key=lambda p: p["date"], reverse=True)
    exp = {"site_title": MAIN_SITE["title"], "base": MAIN_SITE["base_url"].rstrip("/"), "author": MAIN_SITE["author"],
           "posts": posts, "order": [p["slug"] for p in pub]}
    return files, exp


def small_site(posts, title="Small Site", templates=None, extra=None):
    files = {"site.json": json.dumps({"title": title, "base_url": "https://small.example.org", "author": "Kim"}) + "\n",
             **(templates or SMALL_TEMPLATES)}
    for name, text in posts.items():
        files[f"content/{name}"] = text
    files.update(extra or {})
    return files


OK_POST = "---\ntitle: All fine\ndate: 2024-05-05\ntags: misc\n---\nNothing wrong here.\n"


def fixtures():
    """Every fixture site the checker builds, under .bench/sites/NAME/."""
    main, exp = main_fixture()
    sites = {"main": main}
    sites["ok"] = small_site({"ok.md": OK_POST})
    sites["edges"] = small_site({
        "crlf.md": post_file(dict(title="Windows line endings", date="2024-02-02"),
                             f"A paragraph\non two lines.\n\n{FENCE}\ncode line\n  indented\n{FENCE}\n").replace("\n", "\r\n"),
        "colon-title.md": "---\ndate:    2024-03-03   \n\ntitle: Python: the good parts\ntags: Python, WEB, python, , web\n---  \nBody.\n",
        "default-slug.md": "---\ntitle: Default slug\ndate: 2024-01-01\ntags:\ndraft: false\n---\nNo tags here.\n",
        "empty-optional.md": "---\ntitle: Empty optional keys\ndate: 2023-12-12\nslug:\ndraft:\n---\nStill published.\n",
        "hidden-draft.md": "---\ntitle: Hidden\ndate: 2025-01-01\ntags: Edge\ndraft: true\n---\nA draft.\n",
        "notes.txt": "Not a post: only .md files are posts.\n",
        "archive/old.md": "No front matter at all, but this folder is not read.\n",
    }, title="Edge Cases")
    sites["empty"] = small_site({
        "one.md": "---\ntitle: One\ndate: 2024-01-01\ntags: alpha\ndraft: true\n---\nDraft one.\n",
        "two.md": "---\ntitle: Two\ndate: 2024-02-01\ndraft: true\n---\nDraft two.\n"}, title="Nothing Yet")
    ph = dict(SMALL_TEMPLATES)
    ph["templates/base.html"] = ("<!DOCTYPE html>\n<html><head><title>{{title}}</title></head>\n<body>"
                                 "<header>{{\tsite_title\t}}</header><main>{{   body   }}</main>\n"
                                 "<footer>{{ not a key }} {x} {{ 'quoted' }} }} {{</footer></body></html>\n")
    sites["placeholders"] = small_site({"ok.md": OK_POST}, title="Placeholder Site", templates=ph)
    bad = dict(SMALL_TEMPLATES)
    bad["templates/post.html"] = SMALL_TEMPLATES["templates/post.html"].replace("</article>", "<p>by {{ author }}</p></article>")
    sites["err-unknown-placeholder"] = small_site({"ok.md": OK_POST}, templates=bad)
    one_bad = {
        "err-no-title": {"no-title.md": "---\ndate: 2024-05-01\ntags: misc\n---\nNo title.\n"},
        "err-bad-date": {"bad-date.md": "---\ntitle: February the 30th\ndate: 2025-02-30\n---\nNo such day.\n"},
        "err-no-front-matter": {"plain.md": "# Just Markdown\n\nNo front matter here.\n"},
        "err-draft-value": {"draft-yes.md": "---\ntitle: Maybe\ndate: 2024-05-02\ndraft: yes\n---\nBody.\n"},
        "err-unknown-key": {"unknown-key.md": "---\ntitle: Who wrote this\ndate: 2024-05-03\nauthor: Sam\n---\nBody.\n"},
        "err-bad-tag": {"bad-tag.md": "---\ntitle: Spaces in tags\ndate: 2024-05-04\ntags: python, web dev\n---\nBody.\n"},
        "err-bad-slug": {"explicit-slug.md": "---\ntitle: Underscores\ndate: 2024-05-06\nslug: Hello_World\n---\nBody.\n"},
        "err-derived-slug": {"Hello World.md": "---\ntitle: A file name with a space\ndate: 2024-05-07\n---\nBody.\n"},
        "err-dup-slug": {"other.md": "---\ntitle: Other\ndate: 2024-05-08\nslug: shared\n---\nBody.\n",
                         "shared.md": "---\ntitle: Shared, a draft\ndate: 2024-05-09\ndraft: true\n---\nBody.\n"},
        "err-two-bad": {"bad-date.md": "---\ntitle: Not a date\ndate: 05/10/2024\n---\nBody.\n",
                        "no-title.md": "---\ntitle:\ndate: 2024-05-11\n---\nAn empty title.\n"},
    }
    for name, posts in one_bad.items():
        sites[name] = small_site({"ok.md": OK_POST, **posts})
    files = {}
    for name, site in sites.items():
        for p, c in site.items():
            files[f".bench/sites/{name}/{p}"] = c
    return files, exp


EXAMPLE = {
    "example/site.json": json.dumps({"title": "Example Blog", "base_url": "https://blog.example.com/", "author": "Alex Doe"}, indent=2) + "\n",
    **{"example/" + k: v for k, v in MAIN_TEMPLATES.items()},
    "example/content/hello.md": "---\ntitle: Hello, world\ndate: 2025-01-10\ntags: intro, Meta\n---\n"
                                "This is the *first* post of the example blog.\n\nIt has [a link](https://example.com/?a=1&b=2).\n",
    "example/content/markdown-tour.md": "---\ntitle: A tour of the Markdown subset\ndate: 2025-02-01\ntags: markdown\n"
                                        "slug: tour\n---\n## Lists\n\n- one\n- **two**\n\n## Code\n\n"
                                        f"{FENCE}python\nprint(\"<hello>\")\n{FENCE}\n\nInline `code` and **strong** text.\n",
    "example/content/ideas.md": "---\ntitle: Ideas\ndate: 2025-03-01\ntags: intro\ndraft: true\n---\nNot published yet.\n",
    "example/static/style.css": "body { font-family: sans-serif; max-width: 42em; margin: 2em auto; }\n",
}

CHECK = r'''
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
'''

SOLUTION_INIT = r'''"""sitegen: builds a static blog from Markdown posts (see SPEC.md)."""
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
'''

SOLUTION_MAIN = '''import sys

from sitegen import main

sys.exit(main(sys.argv[1:]))
'''


def build():
    sites, exp = fixtures()
    return Task(
        name="build-py-sitegen", prompt=PROMPT,
        files={"SPEC.md": SPEC, "README.md": README, **EXAMPLE},
        hidden={".bench/check.py": CHECK, ".bench/expected.json": json.dumps({"main": exp}, indent=1) + "\n", **sites},
        hidden_cmd="python3 -I .bench/check.py",
        total=23,
        meta={"kind": "build", "domain": "web", "lang": "python", "difficulty": "medium",
              "source": "written spec, hidden checks on fixture sites (23)"},
        solution={"sitegen/__init__.py": SOLUTION_INIT, "sitegen/__main__.py": SOLUTION_MAIN})
