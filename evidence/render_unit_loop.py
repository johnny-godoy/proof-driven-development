"""Make a page where a person moves a unit through the loop with the verified code.

    cargo run -q --locked -p pdd-driver --example unit_loop_steps > /tmp/steps.json
    python3 evidence/render_unit_loop.py /tmp/steps.json evidence/unit-loop.html

The page holds the table of every step that the compiled functions gave, and it holds no rule of its own. The stories
are lists of outcomes. This script plays each story against the table and stops when it does not end as its last caption
says, so a caption cannot claim something that the code does not do.
"""

import json
import sys
from pathlib import Path

# Each story: its name, the last stage, and its steps as (outcome, what it shows). A step marked "!" must change nothing.
STORIES = [
    ("From start to finish", 8, [
        ("spec-done", "The spec is written, with examples from your source."),
        ("new-text", "The statements are written and go to the attack at once."),
        ("round-gap", "Round one finds a wrong version that the statements accept."),
        ("new-text", "The statements now reject it. The new text is attacked again."),
        ("round-clean", "Round two finds no gap."),
        ("statements-reviewed", "The review is done. The code starts, and your page opens at the same time."),
        ("code-done", "The code is proved while you read."),
        ("code-reviewed", "The code is reviewed. Now only your approval is missing, so the unit waits."),
        ("you-approve", "You approve. The last check of the whole branch can run."),
        ("branch-checked", "Finished. You merge the code."),
    ]),
    ("An agent sends it back twice, then it asks you", 1, [
        ("spec-done", "The spec is written."),
        ("new-text", "The statements are written."),
        ("round-clean", "The attack finds no gap."),
        ("agent-statements", "The reviewer finds a missing case and sends the unit back. One time is left."),
        ("new-text", "New statements, new attack."),
        ("round-clean", "No gap."),
        ("agent-statements", "The reviewer sends it back again. No time is left."),
        ("new-text", "New statements, new attack."),
        ("round-clean", "No gap."),
        ("!agent-statements", "The reviewer wants to send it back a third time. Nothing moves: this is a question for you now."),
        ("you-statements", "You decide to send it back. The rounds start again, and an agent has two times again."),
    ]),
    ("Your approval of an older text does not count", 7, [
        ("spec-done", "The spec is written."),
        ("new-text", "The statements are written."),
        ("round-clean", "No gap."),
        ("statements-reviewed", "Your page opens, and the code starts."),
        ("code-done", "The code is proved."),
        ("agent-statements", "The code review finds a hole in the statements. They change while you read the old page."),
        ("new-text", "The new text is attacked."),
        ("round-clean", "No gap."),
        ("statements-reviewed", "The page with the new text opens."),
        ("!you-approve-old", "Your approval of the old text arrives. It changes nothing."),
        ("code-done", "The code for the new text is proved."),
        ("code-reviewed", "The unit still waits for you, because you did not approve the new text."),
        ("you-approve", "You approve the new text. Now the last check can run."),
    ]),
    ("Five rounds with a gap, then it asks you", 3, [
        ("spec-done", "The spec is written."),
        *[s for n in range(1, 5) for s in (("new-text", f"Round {n} starts."), ("round-gap", f"Round {n} finds a gap."))],
        ("new-text", "The last round starts."),
        ("round-gap", "The fifth round finds a gap. The driver stops here and asks you, before it repairs the gap."),
        ("!new-text", "New statements do not count now. Only your answer moves the unit."),
        ("you-rounds", "You let it go on, with five new rounds."),
    ]),
]

TEMPLATE = r"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>What a unit does next</title>
<meta name="claude:search" content="A live simulation of a development loop. A person presses what happens next, for example a finding or an approval, and sees where the unit goes and what it waits for. Four short stories play by themselves with captions. It looks like a row of nine steps under a sky-blue header band.">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Outfit:wght@600&family=Inter:wght@400;600&display=swap" rel="stylesheet">
<style>
:root{color-scheme:light dark;--bg:light-dark(#fff,#0b1726);--ink:light-dark(#10223a,#e8eef6);--sky:light-dark(#4fb3e8,#123a5c);--soft:light-dark(#eef6fb,#11233a);--line:light-dark(#cfe0ea,#24405e);--edge:light-dark(#66798c,#8397ac);--mark:light-dark(#a84300,#ff9d57);--you:light-dark(#fff0e4,#3a2413);--muted:light-dark(#4a5d73,#a9b8c9)}
:root[data-theme=light]{color-scheme:light}:root[data-theme=dark]{color-scheme:dark}
*{box-sizing:border-box;min-width:0}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.55 Inter,system-ui,sans-serif;overflow-x:clip}
h1,h2{font:600 24px/1.1 Outfit,Inter,sans-serif;margin:0 0 12px}h1{font-size:clamp(32px,5vw,46px)}
.band{padding:clamp(20px,3vw,40px) max(5vw,16px)}.wrap{max-width:1240px;margin:0 auto}
header{background:var(--sky);color:light-dark(#0b1726,#e8eef6)}header p{max-width:70ch;margin:0;font-size:17px}
ol.map{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(9,1fr);gap:22px}
.map li{position:relative;border:1px solid var(--edge);border-radius:10px;padding:10px 6px;text-align:center;font-size:14px;line-height:1.25;background:var(--soft);display:grid;align-content:center;min-height:76px}
.map li:not(:last-child)::after{content:"";position:absolute;right:-19px;top:50%;width:14px;height:10px;transform:translateY(-50%);background:var(--edge);clip-path:polygon(0 40%,50% 40%,50% 0,100% 50%,50% 100%,50% 60%,0 60%)}
.map li[aria-current]{background:var(--ink);color:var(--bg);font-weight:600;border-color:var(--ink)}
.map li.you[aria-current]{background:var(--you);color:var(--ink);border:3px solid var(--mark)}
.map small{display:block;font-size:13px}
.now{display:grid;grid-template-columns:repeat(4,1fr);gap:16px;margin:20px 0 0}
.now div{border-top:2px solid var(--edge);padding-top:8px}.now dt{font-size:14px;color:var(--muted)}.now dd{margin:0;font-weight:600;font-size:18px;line-height:1.3}
.cap{min-height:3.2em;font-size:19px;line-height:1.4;margin:0 0 16px;max-width:70ch}
.cols{display:grid;grid-template-columns:repeat(3,1fr);gap:24px}
button{font:16px/1.3 Inter,system-ui,sans-serif;min-height:44px;padding:8px 14px;border-radius:8px;border:1px solid var(--edge);background:var(--bg);color:var(--ink);cursor:pointer;text-align:left}
.cols button{display:block;width:100%;margin-bottom:8px}
button[aria-disabled=true]{border-style:dashed;border-color:var(--line);color:var(--muted)}
button.go{background:var(--ink);color:var(--bg);font-weight:600}
.row{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:12px}
button[aria-pressed=true]{border:2px solid var(--mark);font-weight:600}
:focus-visible{outline:3px solid var(--mark);outline-offset:2px}
.note{color:var(--muted);max-width:75ch;margin:0 0 12px}
@media(max-width:900px){ol.map{grid-template-columns:repeat(3,1fr)}.map li:nth-child(3n)::after{display:none}.now{grid-template-columns:repeat(2,1fr)}.cols{grid-template-columns:1fr}}
@media(max-width:420px){ol.map{grid-template-columns:repeat(2,1fr)}.map li::after,.map li:nth-child(3n)::after{display:none!important}}
</style>
</head>
<body>
<header class="band"><div class="wrap"><h1>What a unit does next</h1>
<p>Play a story, or press what happens and see where the unit goes. Every step on this page is a result of the proved code: it holds all __UNITS__ situations that a unit can reach with five attack rounds, and the __STEPS__ steps between them.</p></div></header>
<main>
<section class="band" aria-labelledby="h-now"><div class="wrap">
<h2 id="h-now">Where the unit is</h2>
<p class="cap" id="cap" role="status"></p>
<ol class="map" id="map"></ol>
<dl class="now"><div><dt>The driver now</dt><dd id="work"></dd></div><div><dt>Your page with the statements</dt><dd id="page"></dd></div><div><dt>Attack rounds left</dt><dd id="rounds"></dd></div><div><dt>An agent may send it back</dt><dd id="agent"></dd></div></dl>
</div></section>
<section class="band" aria-labelledby="h-play" style="background:var(--soft)"><div class="wrap">
<h2 id="h-play">Play a story</h2>
<div class="row" id="stories"></div>
<div class="row"><button id="step" class="go" type="button">Next step</button><button id="auto" type="button">Play by itself</button><button id="again" type="button">Start again</button></div>
</div></section>
<section class="band" aria-labelledby="h-try"><div class="wrap">
<h2 id="h-try">Or decide what happens</h2>
<p class="note">A dashed button changes nothing in this situation. You can press it too, to see that.</p>
<div class="cols" id="cols"></div>
</div></section>
</main>
<script id="data" type="application/json">__DATA__</script>
<script>
{
const D = JSON.parse(document.getElementById('data').textContent), $ = i => document.getElementById(i);
const STAGES = ['Write the spec', 'Write the statements', 'Attack the statements', 'Repair the gaps', 'Review the statements', 'Write and prove the code', 'Review the code', 'Check the whole branch', 'Finished'];
const WORK = {WriteSpec: 'Writes the spec', WriteStatements: 'Writes the statements', AttackStatements: 'Attacks the statements', KillSurvivors: 'Repairs the gaps', ReviewStatements: 'Reviews the statements', WriteCode: 'Writes and proves the code', ReviewCode: 'Reviews the code', CheckBranch: 'Checks the whole branch', AskAfterLastRound: 'Waits for you: the rounds are used', WaitForApproval: 'Waits for your approval', Finished: 'Nothing. You merge the code'};
const GROUPS = [['The work goes on', {'spec-done': 'The spec is written', 'new-text': 'New statements are ready', 'round-clean': 'An attack round finds no gap', 'round-gap': 'An attack round finds a gap', 'statements-reviewed': 'The statements pass the review', 'code-done': 'The code is proved', 'code-reviewed': 'The code passes the review', 'branch-checked': 'The whole branch passes'}],
['An agent finds a problem', {'agent-statements': 'In the statements', 'agent-spec': 'In the spec', 'agent-code': 'Only in the code'}],
['You answer', {'you-approve': 'I approve these statements', 'you-approve-old': 'I approve an older text', 'you-statements': 'Change the statements', 'you-spec': 'Change the spec', 'you-code': 'Do only the code again', 'you-rounds': 'Go on after the last round'}]];
const NAMES = Object.assign({}, ...GROUPS.map(g => g[1]));
const make = (t, text) => { const e = document.createElement(t); e.textContent = text; return e; };
const still = matchMedia('(prefers-reduced-motion: reduce)');
let at = 0, story = 0, done = 0, timer = null;
const unit = () => D.table.units[at], waits = u => ['AskAfterLastRound', 'WaitForApproval'].includes(u.work);
for (const s of STAGES) $('map').append(make('li', s));
D.stories.forEach((s, i) => { const b = make('button', s.name); b.type = 'button'; b.id = 'story-' + i; b.onclick = () => { stop(); begin(i); }; $('stories').append(b); });
for (const [title, items] of GROUPS) {
  const c = document.createElement('div'); c.setAttribute('role', 'group'); c.setAttribute('aria-label', title);
  c.append(make('p', title));
  for (const [o, text] of Object.entries(items)) {
    const b = make('button', text); b.type = 'button'; b.dataset.o = o;
    b.onclick = () => { stop(); const moved = move(o); story = -1; show((moved ? '' : 'Nothing changes: ') + text + '.'); };
    c.append(b);
  }
  $('cols').append(c);
}
function move(o) { const to = unit().steps[o]; if (to == null) return false; at = to; return true; }
function show(caption) {
  const u = unit();
  $('cap').textContent = caption;
  [...$('map').children].forEach((li, i) => {
    const here = i === u.stage; li.textContent = STAGES[i]; if (i === 3) li.append(make('small', 'then attack again')); li.classList.toggle('you', here && waits(u));
    if (here) { li.setAttribute('aria-current', 'step'); if (waits(u)) li.append(make('small', 'waits for you')); } else li.removeAttribute('aria-current');
  });
  $('work').textContent = WORK[u.work];
  $('page').textContent = u.page ? 'Open' : u.approved ? 'Approved' : 'Closed';
  $('rounds').textContent = u.rounds + ' of ' + D.table.limit;
  $('agent').textContent = {AskOnly: 'No, it asks you', RedoCode: 'Only the code', SendBack: 'Yes'}[u.agent] + (u.sendBacks ? ' (' + u.sendBacks + ' left)' : ' (none left)');
  for (const b of $('cols').querySelectorAll('button')) b.setAttribute('aria-disabled', unit().steps[b.dataset.o] == null);
  D.stories.forEach((s, i) => $('story-' + i).setAttribute('aria-pressed', i === story));
}
function begin(i) { story = i; at = 0; done = 0; show('A unit starts. Press "Next step".'); }
function step() {
  if (story < 0) { begin(0); return; }
  const s = D.stories[story].steps[done];
  if (!s) { stop(); return; }
  move(s[0].replace('!', '')); done++; show(s[1]);
  if (done === D.stories[story].steps.length) stop();
}
function stop() { clearInterval(timer); timer = null; $('auto').textContent = 'Play by itself'; }
$('step').onclick = () => { stop(); step(); };
$('again').onclick = () => { stop(); begin(Math.max(story, 0)); };
$('auto').onclick = () => {
  if (timer) { stop(); return; }
  if (story < 0 || done === D.stories[story].steps.length) begin(Math.max(story, 0));
  $('auto').textContent = 'Pause'; step(); timer = setInterval(step, 3500);
};
begin(0); for (let i = 0; i < 6; i++) step();
}
</script>
</body>
</html>
"""


def play(units, story):
    """The last unit of a story, or a message about the first step that the code does not do."""
    name, last, steps = story
    at = 0
    for outcome, caption in steps:
        to = units[at]["steps"].get(outcome.lstrip("!"))
        if (to is None) != outcome.startswith("!"):
            sys.exit(f"{name}: '{outcome}' does not do what the caption says: {caption}")
        at = at if to is None else to
    if units[at]["stage"] != last:
        sys.exit(f"{name}: it ends at stage {units[at]['stage']}, not {last}")
    return units[at]


def main():
    table = json.loads(Path(sys.argv[1]).read_text())
    for story in STORIES:
        play(table["units"], story)
    data = {"table": table, "stories": [{"name": n, "steps": s} for n, _, s in STORIES]}
    page = TEMPLATE.replace("__UNITS__", str(len(table["units"]))).replace("__STEPS__", str(sum(len(u["steps"]) for u in table["units"])))
    Path(sys.argv[2]).write_text(page.replace("__DATA__", json.dumps(data, separators=(",", ":")).replace("</", "<\\/")))
    print(f"wrote {sys.argv[2]}: {len(STORIES)} stories, each played against the code")


if __name__ == "__main__":
    main()
