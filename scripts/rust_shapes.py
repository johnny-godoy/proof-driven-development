"""Read the shapes of Verus spec functions and statements from source text.

The loop scripts judge a unit whose spec has one or more functions under
mutation: every `pub open spec fn spec_<name>` in core/src/<unit>/spec.rs. A
mutant of `spec_<name>` is a function `mutant_<name>` with the same parameter
and result types. A statement says in its proof `<statement>_holds` which spec
function it is about, by ensuring `<statement>(<params>, spec_<name>(<params>))`.

Parameter lists can hold types with parentheses and commas, such as
`h: spec_fn(Entry) -> Hash` or `m: Map<K, V>`, so this module matches brackets
instead of using a regular expression for the list.
"""

import re

OPEN, CLOSE = "([{", ")]}"
CLAUSE = re.compile(r"\b(?:decreases|recommends|requires|ensures|via|when|opens_invariants|no_unwind)\b")


def closing(text, i):
    """Index just after the bracket that closes the one at text[i]."""
    depth = 0
    for j in range(i, len(text)):
        if text[j] in OPEN:
            depth += 1
        elif text[j] in CLOSE:
            depth -= 1
            if depth == 0:
                return j + 1
    raise ValueError(f"unbalanced bracket at offset {i}")


def split_top(text):
    """Split on commas outside (), [], {} and the <> of a generic type. Refuse unbalanced text.

    A `<` opens a generic only right after a name (`Seq<`, `Seq::<`); `->`, `<=`, `>=` and a comparison
    written with spaces (`a < b`) are not brackets.
    """
    parts, depth, angles, cur = [], 0, 0, ""
    for k, ch in enumerate(text):
        if ch in OPEN:
            depth += 1
        elif ch in CLOSE:
            depth -= 1
            if depth < 0:
                raise ValueError("unbalanced brackets")
        elif ch == "<" and re.match(r"[\w:]", text[k - 1:k] or " ") and text[k + 1:k + 2] not in ("=", " ", "<"):
            angles += 1
        elif ch == ">" and angles > 0 and text[k - 1:k] not in ("-", " ", "=") and text[k + 1:k + 2] != "=":
            angles -= 1
        if ch == "," and depth == 0 and angles == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if depth != 0:
        raise ValueError("unbalanced brackets")
    if cur.strip():
        parts.append(cur)
    return [x.strip() for x in parts]


def params(text):
    """Split 'a: A, b: B' into [('a', 'A'), ('b', 'B')], with each type on one line."""
    out = []
    for part in split_top(text):
        name, _, typ = part.partition(":")
        out.append((name.strip(), " ".join(typ.split())))
    return out


def spec_fn(text, name):
    """The shape of `pub open spec fn <name>(...) -> R ... { ... }` in text, or None.

    Returns a dict with start, end (just after the closing brace), params (the text
    of the parameter list), ret (the result type) and body_start (index of the
    opening brace of the body). `name` is a regular expression for the name.
    """
    m = re.search(rf"pub\s+open\s+spec\s+fn\s+({name})\s*\(", text)
    if not m:
        return None
    p_open = m.end() - 1
    p_close = closing(text, p_open)
    rest = text[p_close:]
    arrow = re.match(r"\s*->\s*", rest)
    if not arrow:
        return None
    ret_start = p_close + arrow.end()
    body_start = text.index("{", ret_start)
    head = text[ret_start:body_start]
    clause = CLAUSE.search(head)
    ret = head[:clause.start()] if clause else head
    return {"name": m.group(1), "start": m.start(), "end": closing(text, body_start),
            "params": text[p_open + 1:p_close - 1], "ret": " ".join(ret.split()), "body_start": body_start}


def spec_functions(spec_text):
    """Names of the functions under mutation: every `pub open spec fn spec_<name>`, in file order."""
    return re.findall(r"pub\s+open\s+spec\s+fn\s+(spec_\w+)\s*\(", spec_text)


def mutant_of(spec_name):
    """`spec_append` -> `mutant_append`."""
    return "mutant_" + spec_name[len("spec_"):]


def spec_of(mutant_name):
    """`mutant_append` -> `spec_append`."""
    return "spec_" + mutant_name[len("mutant_"):]


def holds_target(code, name):
    """The spec function that `proof fn <name>_holds` is about, and its parameter names.

    Returns (spec_name, [param names]) when the proof ensures exactly
    `<name>(<params>, spec_<x>(<params>))`, else (None, params).
    """
    m = re.search(rf"\bproof\s+fn\s+{name}_holds\s*\(", code)
    if not m:
        return None, []
    p_close = closing(code, m.end() - 1)
    names = [p for p, _ in params(code[m.end():p_close - 1])]
    e = re.match(rf"\s*ensures\s+{name}\s*\(", code[p_close:])
    if not e:
        return None, names
    c_open = p_close + e.end() - 1
    inner = code[c_open + 1:closing(code, c_open) - 1]
    after = code[closing(code, c_open):]
    if not re.match(r"\s*,?\s*\{", after):
        return None, names
    args = split_top(inner)
    if len(args) != len(names) + 1 or args[:-1] != names:
        return None, names
    call = re.fullmatch(r"(spec_\w+)\s*\((.*)\)", args[-1], re.S)
    if not call or [a for a in split_top(call.group(2))] != names:
        return None, names
    return call.group(1), names
