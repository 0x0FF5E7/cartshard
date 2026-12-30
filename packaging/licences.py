#!/usr/bin/env python3
"""Writes the licences of everything that is inside the packages: licences.py <folder of the tools> <file to write>.

Most licences ask that their text goes with each copy of the program. The list comes from Cargo, so it follows the libraries.
A library without a text stops the build, unless its licence is one of STANDARD, whose text does not depend on its author.
"""
import json
import pathlib
import re
import subprocess
import sys

TARGETS = ["x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu"]
PLAYER = ["--offline", "--locked", "--features", "cartshard-player/retroarch"]
FILE = re.compile(r"(un)?(licen[sc]e|copying|copyright|notice)([-_. ].*)?$", re.IGNORECASE)
CODE = {".rs", ".py", ".cfg", ".h", ".c"}
# Libraries that forgot to pack their text, under a licence that needs the name of an author.
AUTHORS = {"vec_extract_if_polyfill": "Copyright (c) the authors of https://github.com/chyyran/vec_extract_if_polyfill"}


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def read(path):
    return pathlib.Path(path).read_text(encoding="utf-8", errors="replace").strip()


tools, output = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
rust = pathlib.Path(run("rustc", "--print", "sysroot").strip(), "share/doc/rust/licenses")
STANDARD = [("Apache-2.0", read(rust / "Apache-2.0.txt")), ("MPL-2.0", read(tools / "MPL-2.0.txt"))]

inside = set()
for target in TARGETS:
    tree = run("cargo", "tree", *PLAYER, "-p", "cartshard-player", "-e", "normal", "--target", target, "--prefix", "none", "--format", "{p}")
    inside |= {tuple(line.split()[:2]) for line in tree.splitlines() if line}
packages = json.loads(run("cargo", "metadata", "--format-version", "1", *PLAYER))["packages"]
libraries = [p for p in packages if (p["name"], "v" + p["version"]) in inside and p["source"]]

texts, rows, missing = [], [], []


def number(text):
    """The place of a text in the list. The same text is written once, whatever its spaces."""
    key = " ".join(text.split())
    for place, (known, _) in enumerate(texts):
        if known == key:
            return place + 1
    texts.append((key, text))
    return len(texts)


for library in sorted(libraries, key=lambda p: (p["name"], p["version"])):
    folder, licence = pathlib.Path(library["manifest_path"]).parent, library["license"] or ""
    files = [f for f in sorted(folder.rglob("*")) if f.is_file() and FILE.match(f.name) and f.suffix not in CODE]
    if library["license_file"]:
        files.append(folder / library["license_file"])
    numbers = {number(read(f)) for f in files}
    if not numbers:
        standard = [text for name, text in STANDARD if name in licence][:1]
        if library["name"] in AUTHORS:
            standard = [read(rust / "MIT.txt").replace("Copyright (c) <year> <copyright holders>", AUTHORS[library["name"]])]
        if "LLVM-exception" in licence:
            standard.append(read(rust / "LLVM-exception.txt"))
        numbers = {number(text) for text in standard}
    if not numbers:
        missing.append(f"{library['name']} {library['version']}: {licence}")
    rows.append(f"{library['name']} {library['version']} | {licence} | {library['repository'] or ''} | {', '.join(map(str, sorted(numbers)))}")
if missing:
    sys.exit("No licence text for:\n" + "\n".join(missing))

line = "=" * 100


def part(title, text):
    return f"{line}\n{title}\n{line}\n\n{text}\n\n"


fonts = sorted(pathlib.Path("apps/player/fonts").glob("LICENSE-*"))
output.write_text(
    "Cartshard, and the licences of everything inside it\n\n"
    "Cartshard is free software, under the GNU General Public License, version 3 or any later version. It comes with no warranty.\n"
    "Its source code is published in the same place as this program.\n\n"
    + part("CARTSHARD: GNU GENERAL PUBLIC LICENSE", read("LICENSE"))
    + part("HD PICTURE: MMPX", read("common/present/LICENSE-MMPX"))
    + "".join(part("FONT: " + f.name.removeprefix("LICENSE-"), read(f)) for f in fonts)
    + part("LIBRARIES: name and version | licence | address | numbers of the texts below", "\n".join(rows))
    + "".join(part(f"TEXT {place}", text) for place, (_, text) in enumerate(texts, 1))
    + part("RUST STANDARD LIBRARY: MIT or Apache-2.0", read(rust / "MIT.txt") + "\n\n" + read(rust / "Apache-2.0.txt"))
    + part("C++ RUNTIME, FROM GCC: GPL-3.0-or-later with this exception", read(rust / "GCC-exception-3.1.txt"))
    + part("ONLY IN THE .exe: MINGW-W64", read("/usr/share/doc/mingw-w64-common/copyright"))
    + part("ONLY IN THE .AppImage: ITS RUNTIME, https://github.com/AppImage/type2-runtime", read(tools / "runtime-licence.txt")),
    encoding="utf-8",
)
print(f"{output}: {len(rows)} libraries, {len(texts)} different texts, {output.stat().st_size // 1024} KB")
