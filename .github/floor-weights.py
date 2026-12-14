#!/usr/bin/env python3
"""Keep a regenerated weights.rs from charging less ref_time than the base branch's.

The PR benchmark run measures every extrinsic of a pallet, at few steps and repeats for
attestation, so a re-run lands somewhere different each time and can lower calls the PR never
touched. For every function present in both files with the same components, each ref_time term
(the base and each component's slope) becomes the larger of the two, and a slope the new run
dropped (its argument generated as `_<component>`) is put back from the base branch. Proof sizes
and database reads/writes are left as generated: they are deterministic and a PR may change them
on purpose.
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
proof_size = re.compile(r"\t\t\t\.saturating_add\(Weight::from_parts\(0, [\d_]+\)\)\n")


def components(args):
    """Component names, without the `_` the generator adds when a component has no slope."""
    return tuple(a.split(":")[0].strip().lstrip("_") for a in args.split(",") if a.strip())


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

    body = slope_term.sub(slope, body)

    # Put back the slopes the new run dropped, after the proof size (or the base) like the
    # generator places them, and give the argument its name back.
    for c, n in old_slopes.items():
        if c in new_slopes or n == 0:
            continue
        term = f"\t\t\t.saturating_add(Weight::from_parts({fmt(n)}, 0).saturating_mul({c}.into()))\n"
        anchor = proof_size.search(body) or base_term.search(body)
        body = body[: anchor.end()] + term + body[anchor.end() :]
        body = re.sub(rf"\b_{c}: u32", f"{c}: u32", body, count=1)
        raised.append(f"{m['name']}: {c} slope restored at {fmt(n)}")
    return body


text = func.sub(floor, open(target).read())
open(target, "w").write(text)
for line in dict.fromkeys(raised):
    print(f"INFO: {target}: {line}")
