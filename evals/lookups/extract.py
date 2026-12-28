"""Turn eval run folders into fine-tuning examples: every model call of every
scenario that PASSED, as the exact request Yap sent (system prompt, tools,
history, tool results) and the answer the model gave.

    python evals/lookups/extract.py out.jsonl <run_dir> [<run_dir> ...]
        [--student-name "Qwen Qwen3.5 4B Q4 K M"]

A teacher model's own name in Yap's system prompt ("running on <name>") is
swapped for the student's, so the student learns the prompt it will see.
"""
import argparse
import json
import pathlib
import re
from collections import defaultdict


def load(run):
    by_scn = defaultdict(lambda: {"calls": {}, "pass": None})
    reqs = {}
    for line in (pathlib.Path(run) / "transcript.jsonl").open(encoding="utf-8"):
        j = json.loads(line)
        t = j.get("type")
        s = j.get("scenario")
        if t == "request":
            reqs[(s, j.get("turn"), j.get("call"), j.get("attempt"))] = j["body"]
        elif t == "response":
            k = (s, j.get("turn"), j.get("call"), j.get("attempt"))
            if k in reqs and isinstance(j.get("body"), dict) and j["body"].get("choices"):
                by_scn[s]["calls"][k] = (reqs[k], j["body"]["choices"][0]["message"])
        elif t == "scenario_end":
            by_scn[s]["pass"] = not j.get("reasons") and not j.get("errors")
    return by_scn


def teacher_name(body):
    sys_msg = body["messages"][0].get("content") or ""
    m = re.search(r"running on (.+?), on this PC", sys_msg)
    return m.group(1) if m else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--student-name", default="Qwen Qwen3.5 4B Q4 K M")
    a = ap.parse_args()
    n_scn = n_pass = 0
    rows = []
    for run in a.runs:
        for s, d in load(run).items():
            n_scn += 1
            if not d["pass"]:
                continue
            n_pass += 1
            for k in sorted(d["calls"], key=lambda k: (k[1] or 0, k[2] or 0, k[3] or 0)):
                body, msg = d["calls"][k]
                name = teacher_name(body)
                text = json.dumps(body["messages"], ensure_ascii=False)
                if name and name != a.student_name:
                    text = text.replace(name, a.student_name)
                target = {"role": "assistant", "content": msg.get("content") or ""}
                if msg.get("tool_calls"):
                    target["tool_calls"] = msg["tool_calls"]
                rows.append({"scenario": s, "messages": json.loads(text), "tools": body.get("tools"),
                             "target": target})
    with open(a.out, "w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(f"{n_pass}/{n_scn} scenarios passed; {len(rows)} examples -> {a.out}")


if __name__ == "__main__":
    main()
