#!/usr/bin/env python3
"""Keep a regenerated weights.rs from charging less ref_time than the base branch's.

The PR benchmark run measures every extrinsic of a pallet, at few steps and repeats for
attestation, so a re-run lands somewhere different each time and can lower calls the PR never
touched. For every function present in both files with the same components, each ref_time term
(the base and each component's slope) becomes the larger of the two. Proof sizes and database
reads/writes are left as generated: they are deterministic and a PR may change them on purpose.
Functions that are new, or whose components changed, keep their generated values.

Lowering a weight is a deliberate change: regenerate it locally with .github/bench.sh and commit
it by hand.

Usage: floor-weights.py <weights.rs> <base weights.rs>
"""
import re
import sys

target, base = sys.argv[1:3]

func = re.compile(
    r"\tfn (?P<name>\w+)\((?P<args>[^)]*)\) -> Weight \{\n.*?\n\t\}\n",
    re.DOTALL,
)
# The base ref_time is the first `Weight::from_parts(N, 0)` not followed by a slope.
base_term = re.compile(r"(\t\tWeight::from_parts\()(?P<n>[\d_]+)(, 0\)\n)")
slope_term = re.compile(
    r"(Weight::from_parts\()(?P<n>[\d_]+)(, 0\)\.saturating_mul\((?P<c>\w+)\.into\(\)\)\))"
)


def components(args):
    return tuple(a.split(":")[0].strip() for a in args.split(",") if a.strip())


def key_functions(text):
    """(name, nth occurrence) -> (components, body); each name appears once per impl block."""
    seen, out = {}, {}
    for m in func.finditer(text):
        n = seen.get(m["name"], 0)
        seen[m["name"]] = n + 1
        out[(m["name"], n)] = (components(m["args"]), m.group(0))
    return out


def ref_times(body):
    b = base_term.search(body)
    slopes = {m["c"]: int(m["n"].replace("_", "")) for m in slope_term.finditer(body)}
    return (int(b["n"].replace("_", "")) if b else None), slopes


def fmt(n):
    return f"{n:_}"


old_funcs = key_functions(open(base).read())
seen, raised = {}, []


def floor(m):
    n = seen.get(m["name"], 0)
    seen[m["name"]] = n + 1
    old = old_funcs.get((m["name"], n))
    body = m.group(0)
    if old is None or old[0] != components(m["args"]):
        return body
    old_base, old_slopes = ref_times(old[1])
    new_base, new_slopes = ref_times(body)

    if old_base is not None and new_base is not None and old_base > new_base:
        body = base_term.sub(lambda t: t[1] + fmt(old_base) + t[3], body, count=1)
        raised.append(f"{m['name']}: base {fmt(new_base)} -> {fmt(old_base)}")

    def slope(t):
        c, new = t["c"], int(t["n"].replace("_", ""))
        if old_slopes.get(c, 0) > new:
            raised.append(f"{m['name']}: {c} slope {fmt(new)} -> {fmt(old_slopes[c])}")
            return t[1] + fmt(old_slopes[c]) + t[3]
        return t.group(0)

    return slope_term.sub(slope, body)


text = func.sub(floor, open(target).read())
open(target, "w").write(text)
for line in dict.fromkeys(raised):
    print(f"INFO: {target}: {line}")
