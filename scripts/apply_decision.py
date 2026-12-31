"""Apply an owner's decision record to the source-coverage matrix.

    python3 scripts/apply_decision.py decisions/NNNN-name.toml spec/coverage.toml

The decision file has:

    id = "0002"
    [[resolve]]                 # one per answered question
    question = "Q1"
    rows = ["R-0259", ...]      # each must be Ambiguous now
    disposition = "Formalized"
    unit = "machine"            # or validator / reason, as the disposition needs
    answer = "..."              # the owner's answer, copied into the row

    [[approve]]                 # approve every Excluded row whose reason starts so
    reason = "v0-scope"
    by = "decision 0001"

Each resolved row gets its new disposition and field, `answer` and
`decision = "<id> <question>"`; its `question` and `default` are removed. The
script refuses a row that is not Ambiguous, so an answer never overwrites a
disposition that was settled another way. It then rewrites the matrix in the
same layout as join_chunks.py.
"""

import sys
import tomllib

from join_chunks import ORDER, q

FIELD = {"Formalized": "unit", "External validator": "validator", "Excluded": "reason"}


def main():
    decision = tomllib.loads(open(sys.argv[1]).read())
    path = sys.argv[2]
    text = open(path).read()
    header = [line for line in text.splitlines() if line.startswith("#")]
    data = tomllib.loads(text)
    rows = {r["id"]: r for r in data["row"]}
    errors = []
    for res in decision.get("resolve", []):
        disp, field = res["disposition"], FIELD[res["disposition"]]
        for rid in res["rows"]:
            r = rows.get(rid)
            if r is None or r["disposition"] != "Ambiguous":
                errors.append(f"{res['question']}: {rid} is not an Ambiguous row")
                continue
            for k in ("question", "default", "unit", "validator", "reason"):
                r.pop(k, None)
            r.update({"disposition": disp, field: res[field], "answer": res["answer"],
                      "decision": f"{decision['id']} {res['question']}"})
            if disp == "Excluded":
                r["approved"] = f"decision {decision['id']}"
    for ap in decision.get("approve", []):
        for r in rows.values():
            if r["disposition"] == "Excluded" and r["reason"].startswith(ap["reason"]) and not r.get("approved"):
                r["approved"] = ap["by"]
    for move in decision.get("move", []):
        r = rows[move["row"]]
        for k in ("unit", "validator", "reason", "approved"):
            r.pop(k, None)
        r.update({"disposition": move["disposition"], FIELD[move["disposition"]]: move[FIELD[move["disposition"]]],
                  "decision": f"{decision['id']} {move['question']}"})
    if errors:
        sys.exit("\n".join(errors))
    order = ORDER + ["answer", "decision", "approved"]
    lines = header + [""]
    for r in data["row"]:
        lines.append("[[row]]")
        lines += [f"{k} = {q(r[k])}" for k in order if k in r]
        lines += [f"{k} = {q(v)}" for k, v in r.items() if k not in order]
        lines.append("")
    for rj in data.get("rejected", []):
        lines += ["[[rejected]]", f"ids = {q(rj['ids'])}", f"reason = {q(rj['reason'])}", ""]
    open(path, "w").write("\n".join(lines))
    left = sum(1 for r in data["row"] if r["disposition"] == "Ambiguous")
    print(f"applied decision {decision['id']}; Ambiguous rows left: {left}")


if __name__ == "__main__":
    main()
