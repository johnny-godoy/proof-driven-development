"""The pictures of the method pages. Each stands where the text says "Diagram: <title> (<what it shows>)".

A picture is real text in boxes, so everyone can read it, it follows the theme, and it wraps on a phone. Only the state
machine has a fixed size. It has a description, and the table below it in the text says the same.
"""

from html import escape


def boxes(items, tag="ol", kind=""):
    return f'<{tag} class="boxes {kind}" role="list">' + "".join(
        f'<li{" class=" + chr(34) + c + chr(34) if c else ""}><b>{escape(name)}</b><span>{escape(text)}</span></li>'
        for name, text, c in items) + f"</{tag}>"


def loop():
    once = boxes([("1. Source", "One authority, cited by section", ""), ("2. Spec", "Easy to compare with the source", "")])
    again = boxes([("3. Statements", "Red: proved for the spec, no code yet", "red"),
                   ("4. Mutants", "Wrong programs try to get through", ""),
                   ("5. Kill", "A new statement stops each survivor", "")])
    end = boxes([("6. Freeze, then code", "Green: every gate passes", "green")])
    return (f'<div class="loop"><div><p class="tag">Once for each unit</p>{once}</div>'
            f'<div class="round"><p class="tag">Again, until no mutant survives</p>{again}</div>'
            f'<div><p class="tag">Only now, the real code</p>{end}</div></div>')


def org():
    return ('<div class="org"><div class="outside"><p class="tag">Independent: nobody can overrule them</p>'
            + boxes([("Auditor (human)", "Approves or rejects each statement", "human"), ("Gatekeeper (CI)", "Runs every gate on every change", "")], "ul")
            + '</div><div class="chain"><p class="tag">The chain of command</p>'
            + boxes([("Product owner (human)", "Owns the source and decides what it leaves open", "human"),
                     ("Orchestrator", "Owns the plan, and is the only agent that talks to people", "")], "ol", "down")
            + '<p class="tag">Eight worker positions report to it, and never talk to each other</p>'
            + '<ul class="chips">' + "".join(f"<li>{w}</li>" for w in (
                "Researcher", "Spec writer", "Theorem writer", "Red team", "Kill writer", "Implementer", "Reviewer", "Reporter"))
            + "</ul></div></div>")


def core():
    return ('<div class="nest"><p class="tag">Outside: moves bytes, and is tested</p>'
            + '<ul class="chips"><li>User interfaces</li><li>Files and storage</li><li>Network</li><li>Output formats</li><li>Other systems</li></ul>'
            + '<div class="gate">One narrow door: outside code calls the core only through one API</div>'
            + '<div class="inner"><p class="tag">The verified core: decides values, and is proved</p><ul class="chips"><li>Calculation</li><li>Validation rules</li><li>Order of steps</li><li>Rounding</li><li>Constants</li></ul></div></div>')


def day():
    def bar(name, parts):
        hours = "".join(f'<i class="{c}" style="left:{a / .24:.2f}%;width:{(b - a) / .24:.2f}%"></i>' for a, b, c in parts)
        said = "; ".join(f"{a}:00 to {b}:00" for a, b, _ in parts)
        return f'<li><b>{name}</b><span class="hours">{said}</span><span class="track" aria-hidden="true">{hours}</span></li>'
    return ('<ul class="day" role="list">' + bar("People review and answer", [(9, 17, "human")]) + bar("Agents work", [(0, 24, "agent")])
            + bar("Long runs: proofs, all the mutants", [(17, 24, "night"), (0, 9, "night")]) + "</ul>"
            + '<p class="ex">The hours are an example. Each person has their own.</p>'
            + boxes([("Start of the day", "The reports and questions are ready", ""), ("End of the day", "The answers and approvals free the night's work", "")]))


def states():
    place = {"Planned": (20, 40), "Ready": (190, 40), "Running": (360, 40), "Gating": (530, 40), "Done": (700, 40), "Blocked": (360, 190)}
    node = "".join(f'<b class="{n.lower()}" style="left:{x}px;top:{y}px">{n}</b>' for n, (x, y) in place.items())
    # The path of each arrow, and the left edge, the top edge and the words of its label.
    lines = [("M130 63H186", 126, 8, "all before are done"), ("M300 63H356", 303, 8, "a free slot"), ("M470 63H526", 478, 8, "a result"),
             ("M640 63H696", 635, 8, "gates pass"), ("M585 86C585 140 300 140 262 90", 340, 98, "a gate fails, a retry is left"),
             ("M415 86V186", 340, 146, "a question, or out of time"), ("M610 86C610 200 560 213 474 213", 610, 146, "no retry is left"),
             ("M360 213C270 213 225 180 225 90", 185, 190, "an answer")]
    edges = "".join(f'<path d="{d}" marker-end="url(#tip)"/>' for d, *_ in lines)
    words = "".join(f'<span style="left:{x}px;top:{y}px">{escape(t)}</span>' for _, x, y, t in lines)
    said = ("A task goes from Planned to Ready, Running, Gating and Done. A failed gate sends it back to Ready while a retry is left. "
            "A question, a timeout or the last failed gate sends it to Blocked. An answer makes it Ready again.")
    return (f'<div class="wide" tabindex="0" role="region" aria-label="Drawing of the states of an operation"><div class="states" role="img" aria-label="{said}">'
            '<svg viewBox="0 0 830 250" aria-hidden="true">'
            '<defs><marker id="tip" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z"/></marker></defs>'
            f"{edges}</svg>{words}{node}</div></div>")


def ladder():
    steps = [("Types", "The compiler checks it on every build", "Lowest cost"), ("Contracts and a solver", "Every input of the real code", "Low to medium"),
             ("Model checking", "Every state of a small model", "Medium"), ("Interactive proof", "Mathematics without a limit", "Highest cost")]
    return '<ol class="ladder" role="list">' + "".join(
        f'<li style="--n:{i}"><b>{i + 1}. {a}</b><span>{b}</span><em>{c}</em></li>' for i, (a, b, c) in enumerate(steps)) + "</ol>"


def levels():
    rows = [("PROVEN", "Every input"), ("BOUNDED", "Every input up to a limit"), ("SAMPLED", "Chosen inputs"), ("MONITORED", "Checked while it runs")]
    aim = {("PROVEN", 0): "The aim", ("PROVEN", 1): "Next best", ("BOUNDED", 0): "Next best", ("BOUNDED", 1): "Third", ("SAMPLED", 0): "Fourth", ("MONITORED", 0): "Fifth"}
    head = "".join(f'<th scope="col">{t}</th>' for t in ("How completely", "ON CODE", "ON LINKED MODEL", "ON MODEL"))
    body = "".join(f'<tr><th scope="row">{n}<small>{escape(t)}</small></th>' + "".join(
        f'<td class="s{len(aim[n, c])}">{aim[n, c]}</td>' if (n, c) in aim else f'<td class="gap">{"A gap" if c == 2 else "Not a step"}</td>' for c in range(3)) + "</tr>" for n, t in rows)
    return f'<div class="scroll" tabindex="0" role="region" aria-label="Table of the guarantee levels"><table class="levels"><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>'


# The words of the "Diagram:" line in the text, up to its bracket.
AT_LINE = {
    "No real code is written until mutants stop surviving": loop,
    "Workers report only to the orchestrator; gates and auditor stay independent": org,
    "Every decision is proved in verified core; outside code only moves bytes": core,
    "Agents work while reviewers sleep, so each day starts with a full queue": day,
    "An operation reaches Done only through the gates": states,
}
# Pictures that the text does not name, after a heading: (caption, picture).
AFTER_HEADING = {
    "The ladder of evidence": ("Each rung costs more. Take the cheapest one that reaches the level", ladder),
    "Guarantee levels and traceability": ("The order in which to give up strength: start at the top left", levels),
}
