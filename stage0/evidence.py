"""Show the evidence of a pull request in the pull request itself (proposal 0015).

    python3 stage0/evidence.py make --base REV OUT     run each script that a commit names, and collect what it makes in OUT
    python3 stage0/evidence.py post OUT                put OUT into one comment on the pull request
    python3 stage0/evidence.py page OUT PAGE.html      put OUT into one page, for a system that links to a file, such as GitLab

`make` runs the code of the change, so CI gives it no right to write. `post` has that right and runs nothing of the change. CI takes
it from the base branch, and it reads OUT as data.

The files go into a commit below refs/evidence/, which is on no branch. So nobody commits them, a clone does not fetch them, and the
pull request still shows them after its merge.

A page becomes a picture, unless the script made one with the same name. When a script only prints, the text becomes a video of a
terminal: a line that starts with "# " is its caption, and one with "$ " is typed. A video becomes a moving picture with a link to the
video, because GitHub does not play a video from a link. A script that fails is shown too, and `make` then ends with 1.

A pull request can build on another one that is still open. Then the comment shows only what this one adds, and names the other branch.

The comment starts with what the newest commit names. The rest, and each text, is folded, so a person sees the pictures first.
"""

import argparse
import base64
import html
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

# Where the scripts put what they make.
PLACES = ("evidence", "docs/pages")
PICTURES = (".jpg", ".png", ".gif")
KEPT = (*PICTURES, ".mp4")
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*")
LONGEST = 6000
# GitHub takes no comment of 65536 characters or more.
LONGEST_COMMENT = 60000
MARK = "<!-- the evidence of this pull request, written by stage0/evidence.py -->"
BOT = "github-actions[bot]"


# ---- make: runs the code of the change ----

def made(repo):
    """{path: when it changed} of the files in the places that git does not track."""
    tracked = set(subprocess.run(["git", "-C", str(repo), "ls-files", "-z", *PLACES], capture_output=True, text=True).stdout.split("\0"))
    files = [path for place in PLACES for path in sorted((repo / place).glob("*")) if path.is_file() and not path.is_symlink()]
    return {path: path.stat().st_mtime_ns for path in files if str(path.relative_to(repo)) not in tracked}


def about(script):
    """What the script says about itself: the comment at its top."""
    lines = []
    for line in script.read_text().splitlines()[1:]:
        if not line.startswith("#"):
            break
        lines.append(line.lstrip("# ").strip())
    return " ".join(lines)


def tool(repo, name):
    here = Path(__file__).resolve().parent
    return str((here / "page_check" if (here / "page_check").is_dir() else repo / "scripts/page_check") / name)


def picture_of_page(repo, page, target):
    subprocess.run(["node", tool(repo, "picture.mjs"), str(page), str(target)], check=True)


def video_of_text(repo, title, text, target):
    """A video of what a script printed. Returns whether there is one: without it, the comment shows the text."""
    with tempfile.TemporaryDirectory() as tmp:
        source, video = Path(tmp) / "printed", Path(tmp) / "video.mp4"
        source.write_text(text)
        try:
            ran = subprocess.run(["node", tool(repo, "record_output.mjs"), title, str(source), str(video)], stdin=subprocess.DEVNULL)
        except FileNotFoundError:
            return False
        if ran.returncode == 0:
            shutil.copy(video, target)
        return ran.returncode == 0


def title_of(name):
    title = Path(name).stem.replace("-", " ").capitalize()
    for word in ("CI", "GitLab", "GitHub"):
        title = re.sub(rf"\b{word}\b", word, title, flags=re.I)
    return title


def moving_picture(video, target):
    """Few colors and few pictures a second keep it small. The recordings are pages with text."""
    for rate, width in ((4, 960), (2, 800)):
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(video), "-vf",
                        f"fps={rate},scale={width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=64[p];[b][p]paletteuse=dither=none",
                        str(target)], check=True)
        if target.stat().st_size < 8_000_000:
            return


def run_script(repo, name, out):
    """Run one script, and copy what it made. Returns its entry of index.json."""
    before = made(repo)
    ran = subprocess.run(["bash", name], cwd=repo, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print(ran.stdout, flush=True)
    new = [path for path, at in made(repo).items() if before.get(path) != at]
    pictures = {path.stem for path in new if path.suffix in (*PICTURES, ".mp4")}
    short, files, words = Path(name).stem, [], []
    for path in new:
        target = out / (path.name if path.stem.startswith(short) else f"{short}-{path.name}")
        if path.suffix == ".jpg" and path.with_suffix(".mp4") in new:
            continue  # the first picture of the video
        if path.suffix in KEPT:
            shutil.copy(path, target)
            files.append(target.name)
        if path.suffix == ".mp4":
            moving_picture(path, target.with_suffix(".gif"))
            files.append(target.with_suffix(".gif").name)
        elif path.suffix == ".html" and path.stem not in pictures:
            picture_of_page(repo, path, target.with_suffix(".jpg"))
            files.append(target.with_suffix(".jpg").name)
        elif path.suffix == ".txt":
            words.append(path.read_text())
    captions = any(line.startswith("# ") for line in ran.stdout.splitlines())
    if ran.stdout.strip() and (not files or captions and not any(f.endswith(".mp4") for f in files)):
        video = out / f"{short}.mp4"
        if video_of_text(repo, title_of(name), ran.stdout, video):
            moving_picture(video, video.with_suffix(".gif"))
            files += [video.name, video.with_suffix(".gif").name]
        else:
            print(f"there is no video of what {name} printed: the lines above say why", flush=True)
    return {"script": name, "about": about(repo / name), "passed": ran.returncode == 0, "printed": ran.stdout[-LONGEST:],
            "files": sorted(files), "words": "\n\n".join(words)[:LONGEST]}


def make(repo, scripts, out, below=()):
    """`below` names the branches that this change builds on."""
    out.mkdir(parents=True, exist_ok=True)
    (out / "below.json").write_text(json.dumps(sorted(below)))
    found = [run_script(repo, name, out) for name in scripts]
    (out / "index.json").write_text(json.dumps(found, indent=2))
    return 0 if all(entry["passed"] for entry in found) else 1


# ---- post: may write, and reads the rest as data ----

def plain(text):
    """Text of the change, which must not become a link, a tag or a message to a person."""
    text = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("@", "@\u200b")
    return re.sub(r"([\\`*_\[\]()#!|~])", r"\\\1", " ".join(text.split()))


def block(text):
    longest = max((len(m) for m in re.findall(r"`+", text)), default=0)
    fence = "`" * max(3, longest + 1)
    return f"{fence}text\n{text.strip()}\n{fence}"


def folded(title, body):
    return f"<details><summary>{title}</summary>\n\n{body}\n\n</details>"


def shown(entry, raw, blob):
    """What one script made: the pictures, and below them the texts, folded."""
    # The top of a script says what it shows, then when it fails, and then what it needs. A reader wants the first part.
    said, *rest = re.split(r"(?=\bIt fails (?:when|if)\b|\bNeeds )", entry["about"], maxsplit=1)
    parts = ["**This script failed, so what you see here may be incomplete.**"] if not entry["passed"] else []
    parts.append(plain(said.strip()))
    for file in entry["files"]:
        if file.endswith(PICTURES):
            video = str(Path(file).with_suffix(".mp4"))
            parts.append(f"![What {entry['script']} made. The text above says what it shows.]({raw}/{file})")
            link = f"[Play the video]({blob}/{video})"
            # A script can make x.gif, x.jpg and x.mp4. One link is enough.
            if video in entry["files"] and link not in parts:
                parts.append(link)
    if entry["words"].strip():
        parts.append(folded("The video as text", block(entry["words"])))
    if entry["printed"].strip():
        printed = block(entry["printed"])
        parts.append(folded("What the script printed", printed) if entry["files"] and entry["passed"] else printed)
    if rest:
        parts.append(folded("How this can fail, and how to run it", plain(rest[0].strip())))
    return parts


def comment(found, head, raw, blob, run, below=()):
    """The text of the comment. `raw` and `blob` are the addresses of the files: as they are, and on a page of GitHub."""
    parts = [MARK, "## Evidence"]
    if below:
        names = ", ".join(f"`{name}`" for name in below)
        parts.append(f"This shows only what this pull request adds. It also contains {names}, and the evidence of that is in its own pull request.")
    for n, entry in enumerate(found):
        title = title_of(entry["script"])
        # A failure is never folded.
        if n == 0 or not entry["passed"]:
            parts += [f"### {title}", *shown(entry, raw, blob)]
        else:
            parts.append(folded(f"<b>{title}</b>", "\n\n".join(shown(entry, raw, blob))))
    parts.append(f"CI made this at commit {head[:10]}. [Everything that it printed]({run}).")
    text = "\n\n".join(parts) + "\n"
    if len(text) > LONGEST_COMMENT and any(entry["printed"] or entry["words"] for entry in found[1:]):
        return comment([found[0], *({**entry, "printed": "", "words": ""} for entry in found[1:])], head, raw, blob, run, below)
    return text


def checked(out):
    """The entries of index.json, when each name in them is harmless and each file is there."""
    found = json.loads((out / "index.json").read_text())
    for entry in found:
        if not re.fullmatch(r"evidence/[A-Za-z0-9][A-Za-z0-9._-]*\.sh", entry["script"]):
            raise SystemExit(f"index.json names a wrong script: {entry['script']!r}")
        for file in entry["files"]:
            if not NAME.fullmatch(file) or not file.endswith(KEPT) or not (out / file).is_file() or (out / file).is_symlink():
                raise SystemExit(f"index.json names a wrong file: {file!r}")
    return found


def branches(out):
    """The branches that the change builds on. The change wrote this file, so a name with an odd character is left out."""
    file = out / "below.json"
    names = json.loads(file.read_text()) if file.is_file() and not file.is_symlink() else []
    return [name for name in names if isinstance(name, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._/-]{0,99}", name)][:20]


def api(method, path, data=None):
    command = ["gh", "api", "-X", method, path] + (["--input", "-"] if data is not None else [])
    ran = subprocess.run(command, input=json.dumps(data) if data is not None else None, capture_output=True, text=True)
    if ran.returncode != 0:
        raise SystemExit(f"{method} {path}: {ran.stdout.strip()} {ran.stderr.strip()}")
    return json.loads(ran.stdout or "null")


def store(repo, number, out, files):
    """Put the files into a commit that is on no branch, and return its name."""
    tree = []
    for file in files:
        content = base64.b64encode((out / file).read_bytes()).decode()
        blob = api("POST", f"{repo}/git/blobs", {"content": content, "encoding": "base64"})
        tree.append({"path": file, "mode": "100644", "type": "blob", "sha": blob["sha"]})
    made_tree = api("POST", f"{repo}/git/trees", {"tree": tree})
    commit = api("POST", f"{repo}/git/commits", {"message": f"evidence of pull request {number}", "tree": made_tree["sha"], "parents": []})
    ref = f"evidence/pr-{number}"
    if any(r["ref"] == f"refs/{ref}" for r in api("GET", f"{repo}/git/matching-refs/{ref}")):
        api("PATCH", f"{repo}/git/refs/{ref}", {"sha": commit["sha"], "force": True})
    else:
        api("POST", f"{repo}/git/refs", {"ref": f"refs/{ref}", "sha": commit["sha"]})
    return commit["sha"]


def post(out, env):
    name, number, head = env["GITHUB_REPOSITORY"], int(env["NUMBER"]), env["HEAD_SHA"]
    repo, server = f"repos/{name}", env["GITHUB_SERVER_URL"]
    if api("GET", f"{repo}/pulls/{number}")["head"]["sha"] != head:
        print("the pull request has a newer commit, and its own run shows the evidence")
        return
    found = checked(out)
    files = sorted({file for entry in found for file in entry["files"]})
    commit = store(repo, number, out, files) if files else ""
    text = comment(found, head, f"https://raw.githubusercontent.com/{name}/{commit}", f"{server}/{name}/blob/{commit}",
                   f"{server}/{name}/actions/runs/{env['GITHUB_RUN_ID']}", branches(out))
    page, old = 1, None
    while old is None and (comments := api("GET", f"{repo}/issues/{number}/comments?per_page=100&page={page}")):
        old = next((c for c in comments if c["user"]["login"] == BOT and c["body"].startswith(MARK)), None)
        page += 1
    if old:
        api("PATCH", f"{repo}/issues/comments/{old['id']}", {"body": text})
    else:
        api("POST", f"{repo}/issues/{number}/comments", {"body": text})


# ---- page: one file with everything in it ----

STYLE = """body{font:17px/1.5 system-ui,sans-serif;max-width:1000px;margin:0 auto;padding:16px;color:#10223a;background:#fff}
video,img{max-width:100%;height:auto;border:1px solid #66798c}pre{overflow:auto;background:#f2f5f8;padding:12px}
:focus-visible,video:focus,video:focus-within{outline:3px solid #0b5cad;outline-offset:3px}summary{cursor:pointer;padding:8px 0;font-weight:600}.failed{border:3px solid #a84300;padding:8px 12px}"""


def as_page(found, out):
    """The evidence as one page that needs no other file. A video plays in it."""
    def data(file, kind):
        return f"data:{kind};base64,{base64.b64encode((out / file).read_bytes()).decode()}"

    def folded_text(title, text):
        return f"<details><summary>{title}</summary><pre tabindex=0>{html.escape(text.strip())}</pre></details>"

    parts = []
    for entry in found:
        title = html.escape(title_of(entry["script"]))
        parts.append(f"<section><h2>{title}</h2>")
        if not entry["passed"]:
            parts.append('<p class="failed">This script failed, so what you see here may be incomplete.</p>')
        parts.append(f"<p>{html.escape(entry['about'])}</p>")
        for file in entry["files"]:
            if file.endswith(".mp4"):
                parts.append(f'<video controls preload="metadata" aria-label="{title}. The text below says the same." src="{data(file, "video/mp4")}"></video>')
            elif str(Path(file).with_suffix(".mp4")) not in entry["files"]:
                kind = {".jpg": "jpeg"}.get(Path(file).suffix, Path(file).suffix[1:])
                parts.append(f'<img alt="What {html.escape(entry["script"])} made. The text above says what it shows." src="{data(file, f"image/{kind}")}">')
        if entry["words"].strip():
            parts.append(folded_text("The video as text", entry["words"]))
        if entry["printed"].strip():
            parts.append(folded_text("What the script printed", entry["printed"]))
        parts.append("</section>")
    head = '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Evidence</title>'
    return f"{head}<style>{STYLE}</style></head><body><main><h1>Evidence</h1>{''.join(parts)}</main></body></html>\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    step = ap.add_subparsers(dest="step", required=True)
    making = step.add_parser("make")
    making.add_argument("--base", required=True)
    making.add_argument("out", type=Path)
    step.add_parser("post").add_argument("out", type=Path)
    page = step.add_parser("page")
    page.add_argument("out", type=Path)
    page.add_argument("page", type=Path)
    args = ap.parse_args()
    if args.step == "page":
        args.page.write_text(as_page(checked(args.out), args.out))
        return 0
    if args.step == "post":
        post(args.out, os.environ)
        return 0
    # Not at the top: `post` runs a copy of this file alone.
    sys.dont_write_bytecode = True  # git would see the files in a project
    from gate_shown import branches_below
    from lib import project_of
    here = Path(__file__).resolve().parent
    named = subprocess.run([sys.executable, str(here / "gate_shown.py"), "--base", args.base], capture_output=True, text=True, check=True)
    repo = project_of(__file__)
    return make(repo, named.stdout.split(), args.out, branches_below(repo, args.base))


if __name__ == "__main__":
    sys.exit(main())
