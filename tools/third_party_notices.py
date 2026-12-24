"""Rebuild THIRD-PARTY-NOTICES.txt from the locked dependencies.

Run from the repository root after changing Cargo.lock or bundled artwork:
    python tools/third_party_notices.py
"""
import json
import os
import re
import subprocess

metadata = json.loads(
    subprocess.check_output(
        "cargo metadata --offline --locked --format-version 1 "
        "--filter-platform x86_64-pc-windows-msvc".split()
    )
)
packages = {p["id"]: p for p in metadata["packages"]}
nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
root = metadata["resolve"]["root"]

# Build dependencies stay in: some of them carry the fonts embedded in the EXE.
reached, queue = set(), [root]
while queue:
    current = queue.pop()
    if current in reached:
        continue
    reached.add(current)
    for dep in nodes[current]["deps"]:
        if any(kind["kind"] in (None, "build") for kind in dep["dep_kinds"]):
            queue.append(dep["pkg"])
reached.discard(root)


def read(path):
    with open(path, encoding="utf-8", errors="replace") as file:
        return file.read().replace("\r\n", "\n").strip()


def license_files(package):
    top = os.path.dirname(package["manifest_path"])
    found = []
    for folder, folders, files in os.walk(top):
        folders[:] = [f for f in folders if f not in ("target", ".git", "tests")]
        for name in files:
            if re.search(r"(?i)^(licen[sc]e|copying|notice|copyright|unlicense)|(OFL|UFL|licen[sc]e).*\.txt$", name):
                if not name.endswith((".rs", ".py")):
                    found.append(os.path.join(folder, name))
    # A choice of licenses needs only one text. Prefer MIT over Apache-2.0.
    expression = package["license"] or ""
    if "AND" not in expression and "MIT" in expression:
        found = [f for f in found if "apache" not in os.path.basename(f).lower()] or found
    return sorted(found)


texts, listing, without_text = {}, [], []
for package in sorted((packages[i] for i in reached), key=lambda p: (p["name"], p["version"])):
    label = f"{package['name']} {package['version']}"
    listing.append(f"{label} | {package['license']} | {package['repository'] or ''}")
    files = license_files(package)
    if not files:
        without_text.append(f"{label} | {package['license']} | {', '.join(package['authors'])}")
    for path in files:
        texts.setdefault(read(path), []).append(label)

for label, path in [
    ("Original project: Claude Code Usage Monitor by Code Zeno", "LICENSE"),
    ("Lucide icons, embedded icon font", "src/icons/Lucide-LICENSE.txt"),
    ("Lobe Icons, provider logos", "src/themes/assets/Lobe-Icons-LICENSE.txt"),
]:
    texts.setdefault(read(path), []).insert(0, label)

line = "=" * 78
out = [
    "Limitik: third-party notices",
    "",
    "Limitik includes the components below. Each remains under its own license.",
    "Product names and logos belong to their owners.",
    "",
    line,
    "Components",
    line,
    *listing,
    "",
    line,
    "Packages published without a license file. Their declared license and authors",
    "are listed here; the standard license texts appear below.",
    line,
    *without_text,
]
for text, labels in sorted(texts.items(), key=lambda item: item[1][0].lower()):
    out += ["", line, "Applies to: " + ", ".join(sorted(set(labels), key=str.lower)), line, text]
with open("THIRD-PARTY-NOTICES.txt", "w", encoding="utf-8", newline="\n") as file:
    file.write("\n".join(out) + "\n")

body = "\n".join(texts)
for name, probe in {
    "MIT": "Permission is hereby granted, free of charge",
    "Apache-2.0": "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
    "BSL-1.0": "Boost Software License",
    "ISC": "Permission to use, copy, modify, and",
    "OFL-1.1": "SIL OPEN FONT LICENSE",
    "Ubuntu-font-1.0": "UBUNTU FONT LICENCE",
    "Unicode-3.0": "UNICODE LICENSE V3",
}.items():
    assert probe.lower() in body.lower(), f"{name} text is missing"
print(f"{len(listing)} components, {len(texts)} texts, {len(without_text)} without a license file")
