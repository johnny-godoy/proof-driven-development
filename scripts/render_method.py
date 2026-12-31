"""Render the method as three pages with pictures, for people. Standard library only.

    python3 scripts/render_method.py [DIRECTORY]      default: docs/pages

The Markdown files in docs/method/ are the only source (proposal 0019), so never edit a page. The script stops when a page does
not have exactly the words of its files, when a file is on no page or on two, and when a picture has no place in the text.
"""

import html
import re
import sys
from pathlib import Path

from method_pictures import AFTER_HEADING, AT_LINE

ROOT = Path(__file__).resolve().parent.parent
FILES = ROOT / "docs/method"
PAGES = {
    "index": ("The method", "How a claim about a program becomes one that you can trust.",
                   ["overview", "the-loop", "spec-and-guarantees", "gates-mutants-and-tests", "guards-and-assumptions"]),
    "how-pdd-runs-it": ("How pdd runs it", "Who does what, in which order, and when it needs you.",
                        ["roles-and-prompts", "parallel-work", "running-on-claude-code", "talking-to-people", "proposals", "starting-a-project"]),
    "background": ("Background", "What the method cannot do, what others do, and where each idea comes from.",
                   ["limits-and-comparisons", "packaging", "sources"]),
}
INLINE = re.compile(r"(?P<code>`[^`]+`)|\\(?P<raw>[*_|\[\]`\\])|\[(?P<text>[^\]]+)\]\((?P<url>[^)\s]+)\)|\*\*(?P<bold>.+?)\*\*|\*(?P<it>[^*\s](?:[^*]*[^*\s])?)\*")

SIGNS = {"<": "less than", "≤": "at most", ">": "more than", "≥": "at least"}


def slug(title):
    return re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")


def inline(text):
    out, at = [], 0
    for m in INLINE.finditer(text):
        out.append(html.escape(text[at:m.start()], quote=False))
        at = m.end()
        if m["code"]:
            code = m["code"][1:-1]
            sign = html.escape(code, quote=False)
            if code in SIGNS:  # A screen reader can skip a sign that stands alone, so the page draws it and says its name.
                sign = f'<!--picture--><span class="sign" data-sign="{html.escape(code)}"><span class="said">{SIGNS[code]}</span></span><!--end-->'
            out.append(f"<code>{sign}</code>")
        elif m["raw"]:
            out.append(html.escape(m["raw"]))
        elif m["url"]:
            out.append(f'<a href="{html.escape(m["url"])}">{inline(m["text"])}</a>')
        else:
            tag = "strong" if m["bold"] else "em"
            out.append(f"<{tag}>{inline(m['bold'] or m['it'])}</{tag}>")
    return "".join(out) + html.escape(text[at:], quote=False)


def cells(row):
    return [c.strip() for c in re.split(r"(?<!\\)\|", row.strip().strip("|"))]


def table(rows):
    names = [re.sub(r"[`*\\]", "", c) for c in cells(rows[0])]
    head = "".join(f'<th scope="col">{inline(c)}</th>' if c else "<td></td>" for c in cells(rows[0]))
    body = "".join("<tr>" + "".join(
        f'<td data-l="{html.escape(names[i] if i < len(names) else "")}">{inline(c)}</td>' for i, c in enumerate(cells(r))) + "</tr>" for r in rows[2:])
    return f'<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>'


def figure(caption, picture):
    return f"<figure><figcaption>{html.escape(caption, quote=False)}</figcaption><!--picture-->{picture()}<!--end--></figure>"


def blocks(text, used):
    """(kind, HTML) of each block. A heading has the kind "h2" or "h3", and its HTML is its title."""
    lines, i = text.splitlines(), 0
    item = re.compile(r"(- |\d+\. )(?:\[ \] )?(.*)")
    while i < len(lines):
        line = lines[i]
        i += 1
        if not line.strip():
            continue
        if line.startswith("```"):
            start = i
            while not lines[i].startswith("```"):
                i += 1
            code = html.escape("\n".join(lines[start:i]), quote=False)
            i += 1
            yield "pre", f'<pre tabindex="0"><code>{code}</code></pre>'
        elif line.startswith("#"):
            marks, title = line.split(" ", 1)
            yield f"h{len(marks)}", title
            if title in AFTER_HEADING:
                used.add(title)
                caption, picture = AFTER_HEADING[title]
                yield "added", figure(caption, picture)
        elif line.startswith("|"):
            rows = [line]
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            yield "table", table(rows)
        elif m := item.fullmatch(line):
            items, numbered = [m[2]], m[1] != "- "
            todo = " class=\"todo\"" if "[ ]" in line[:6] else ""
            while i < len(lines) and (m := item.fullmatch(lines[i])) and (m[1] != "- ") == numbered:
                items.append(m[2])
                i += 1
            tag = "ol" if numbered else "ul"
            yield "list", f"<{tag}{todo}>" + "".join(f"<li>{inline(x)}</li>" for x in items) + f"</{tag}>"
        elif m := re.fullmatch(r"\*Diagram: (.+?) \((.+)\)\*", line):
            if m[1] not in AT_LINE:
                raise SystemExit(f"nobody drew this picture: {m[1]}")
            used.add(m[1])
            yield "diagram", figure(f"{m[1]} ({m[2]})", AT_LINE[m[1]])
        else:
            yield "p", f"<p>{inline(line)}</p>"


def words(text):
    return re.findall(r"\w+", text)


def words_of_source(text):
    text = re.sub(r"\\(?=[*_|\[\]`])", "", text)
    text = re.sub(r"\]\([^)\s]+\)", "]", re.sub(r"^\*Diagram: ", "", text, flags=re.M))
    return words(re.sub(r"^\d+\. ", "", re.sub(r"^```\w*$", "", text, flags=re.M), flags=re.M))


def words_of_page(page):
    page = re.sub(r"<!--picture-->.*?<!--end-->", " ", page, flags=re.S)
    page = re.sub(r"</?(?:code|strong|em|a)\b[^>]*>", "", page)
    return words(html.unescape(re.sub(r"<[^>]+>", " ", page)))


def chapter(text, used):
    out, nav, checked = [], [], []
    for kind, body in blocks(text, used):
        if kind[0] == "h" and kind[1:].isdigit():
            if kind != "h1":
                nav.append((kind, body))
            out.append(f'<{kind} id="{slug(body)}">{inline(body)}</{kind}>' if kind != "h1" else f'<p class="lead">{inline(body)}</p>')
        else:
            out.append(body)
        if kind != "added":
            checked.append(out[-1])
    if words_of_page("\n".join(checked)) != words_of_source(text):
        raise SystemExit("the page does not have the words of its file: " + next(
            f"{a} is not {b}" for a, b in zip(words_of_page("\n".join(checked)) + [""], words_of_source(text) + [""]) if a != b))
    return "\n".join(out), nav


def links(page, own, where):
    """A title of a chapter in quotes, such as "What this does not guarantee", becomes a link to it."""
    def link(m):
        name = where.get(m[1])
        return m[0] if name is None else f'"<a href="{"" if name == own else name + ".html"}#{slug(m[1])}">{m[1]}</a>"'
    return re.sub(r'"([A-Z][^"<>]{3,60})"(?=[^<>]*<)', link, page)


STYLE = (Path(__file__).resolve().parent / "method_page.css").read_text()


def main():
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "docs/pages"
    target.mkdir(parents=True, exist_ok=True)
    listed = [f for _, _, files in PAGES.values() for f in files]
    if sorted(listed) != sorted(p.stem for p in FILES.iterdir()):
        raise SystemExit("each file of docs/method/ must be on exactly one page")
    used, made, where = set(), {}, {}
    for name, (_, _, files) in PAGES.items():
        made[name] = [chapter((FILES / f"{f}.md").read_text(), used) for f in files]
        where |= {title: name for _, nav in made[name] for _, title in nav}
    if lost := (set(AT_LINE) | set(AFTER_HEADING)) - used:
        raise SystemExit(f"these pictures have no place in the text: {sorted(lost)}")
    for name, (title, about, _) in PAGES.items():
        pages = "".join(f'<a href="{n}.html"{" aria-current=page" if n == name else ""}>{t}</a>' for n, (t, *_) in PAGES.items())
        nav = "".join(f'<a class="{k}" href="#{slug(t)}">{inline(t)}</a>' for _, part in made[name] for k, t in part)
        body = links("\n".join(b for b, _ in made[name]), name, where)
        (target / f"{name}.html").write_text(
            f'<!DOCTYPE html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{title}</title>\n'
            f'<meta name="claude:search" content="A chapter of the handbook of Proof-Driven Development. {about} A long page to read, with pictures, tables and a list of its sections, under a sky-blue header band.">\n'
            f'<link href="https://fonts.googleapis.com/css2?family=Outfit:wght@600&family=Inter:wght@400;600&display=swap" rel="stylesheet"><style>{STYLE}</style></head>\n'
            f'<body><header><nav aria-label="Pages">{pages}</nav><h1>{title}</h1><p>{about}</p></header>\n'
            f'<div class="page"><details class="toc" open><summary>On this page</summary><nav aria-label="On this page">{nav}</nav></details><main>{body}</main></div>\n'
            "<script>if (innerWidth < 1000) document.querySelector('.toc').open = false;</script></body></html>\n")
        print(f"wrote {target / name}.html: {len(words_of_page(body))} words")


if __name__ == "__main__":
    main()
