#!/usr/bin/env python3
"""Write a CycloneDX SBOM listing every crate in a Cargo.lock.

Image scanners find Rust crates only when the binaries were built with cargo-auditable, which
this workspace cannot use: it would also embed its data in the runtime Wasm and change the
runtime hash. The lock file is the next best source, so the node image ships this SBOM and
scanners that read SBOM files inside an image (Trivy does, for any `*.cdx.json`) report on the
crates from it.

The lock file covers the whole workspace, so the list is a superset of what any one binary
links: it also has build and dev dependencies, and crates only used by the runtime Wasm.

Workspace members (packages without a `source`) get no purl, so a scanner does not look them
up as if they were published crates. The output has no timestamp or serial number, so the same
lock file always gives the same bytes.

Needs only the standard library (tomllib: Python 3.11+).

Usage: cargo-lock-to-cyclonedx.py <Cargo.lock> <output.cdx.json> [name]
"""
import json
import sys
import tomllib
from urllib.parse import quote

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def purl(package):
    """Package URL of a crate, or None for a workspace member."""
    source = package.get("source")
    if source is None:
        return None
    base = f"pkg:cargo/{quote(package['name'], safe='')}@{quote(package['version'], safe='')}"
    if source == CRATES_IO:
        return base
    kind, _, location = source.partition("+")
    if kind == "git":
        # git+<url>?<branch|tag|rev>=<x>#<commit>: pin the purl to the locked commit.
        url, _, commit = location.partition("#")
        url = url.partition("?")[0]
        vcs_url = f"git+{url}@{commit}" if commit else f"git+{url}"
        return f"{base}?vcs_url={quote(vcs_url, safe='')}"
    # Any other registry.
    return f"{base}?repository_url={quote(location, safe='')}"


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__.strip().splitlines()[-1])
    lock_path, out_path = sys.argv[1:3]
    name = sys.argv[3] if len(sys.argv) == 4 else "creditcoin3"

    with open(lock_path, "rb") as lock_file:
        packages = tomllib.load(lock_file)["package"]

    # A `dependencies` entry is "name", "name version" or "name version (source)": cargo writes
    # the shortest form that is unambiguous within the lock file, so index all three. The
    # source of a dependency entry leaves out the `#<commit>` that a git package's own has.
    refs = {}
    by_key = {}
    for package in packages:
        ref = purl(package) or f"{package['name']}@{package['version']}"
        if ref in refs.values():
            sys.exit(f"duplicate package in {lock_path}: {ref}")
        refs[id(package)] = ref
        keys = [package["name"], f"{package['name']} {package['version']}"]
        if "source" in package:
            keys.append(f"{keys[1]} ({package['source'].partition('#')[0]})")
        for key in keys:
            by_key.setdefault(key, []).append(ref)

    def resolve(dependency):
        matches = by_key.get(dependency, [])
        if len(matches) != 1:
            sys.exit(f"cannot resolve dependency '{dependency}' in {lock_path}")
        return matches[0]

    components = []
    dependencies = []
    members = []
    for package in packages:
        ref = refs[id(package)]
        component = {
            "type": "library",
            "bom-ref": ref,
            "name": package["name"],
            "version": package["version"],
        }
        if "checksum" in package:
            component["hashes"] = [{"alg": "SHA-256", "content": package["checksum"]}]
        if "source" in package:
            component["purl"] = ref
        else:
            members.append(ref)
        components.append(component)
        dependencies.append(
            {
                "ref": ref,
                "dependsOn": sorted({resolve(d) for d in package.get("dependencies", [])}),
            }
        )

    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "tools": [{"name": "cargo-lock-to-cyclonedx.py"}],
            "component": {"type": "application", "bom-ref": name, "name": name},
        },
        "components": components,
        "dependencies": [{"ref": name, "dependsOn": sorted(members)}] + dependencies,
    }
    with open(out_path, "w", encoding="utf-8", newline="\n") as out_file:
        json.dump(bom, out_file, separators=(",", ":"))
        out_file.write("\n")
    print(f"{out_path}: {len(components)} crates from {lock_path}", file=sys.stderr)


if __name__ == "__main__":
    main()
