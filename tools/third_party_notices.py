"""Collect the license texts of the crates that go into the Windows programs."""

import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ("nfsmw", "nfsmw-launcher")
FEATURES = "nfsmw/mimalloc,nfsmw/multiplayer,nfsmw/native-dlss"
TARGET = "x86_64-pc-windows-msvc"
TEXT = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense|ofl|ufl)", re.I)


def metadata():
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET]
    command += ["--no-default-features", "--features", FEATURES]
    return json.loads(subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)


def linked(data):
    """The outside crates the programs link or run while building, without test-only ones."""
    packages = {package["id"]: package for package in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    open_ids = [key for key, package in packages.items() if package["name"] in PACKAGES]
    if len(open_ids) != len(PACKAGES):
        raise ValueError("Cannot find the released packages")
    seen = set(open_ids)
    while open_ids:
        for dep in nodes[open_ids.pop()]["deps"]:
            if dep["pkg"] not in seen and any(kind["kind"] != "dev" for kind in dep["dep_kinds"]):
                seen.add(dep["pkg"])
                open_ids.append(dep["pkg"])
    return sorted((packages[key] for key in seen if packages[key]["source"]), key=lambda p: (p["name"], p["version"]))


def texts(package):
    """License files at the top of a crate, in its fonts folder, or beside it in its Git repository."""
    folder = Path(package["manifest_path"]).parent
    folders = [folder, folder / "fonts", folder / "LICENSES"]
    if package["source"].startswith("git+"):
        folders.append(folder.parent)
    files = {file for place in folders if place.is_dir() for file in place.iterdir() if TEXT.search(file.name)}
    if package["license_file"]:
        files.add(folder / package["license_file"])
    for file in sorted(files):
        if file.is_file() and file.suffix.lower() not in (".rs", ".toml", ".json", ".ttf", ".otf", ".html"):
            yield file.name, file.read_text(encoding="utf-8", errors="replace").strip()


def notices(data):
    listed, found = [], {}
    for package in linked(data):
        name = f"{package['name']} {package['version']}"
        listed.append(f"{name} - {package['license'] or 'see text'} - {package['repository'] or 'crates.io'}")
        for file, text in texts(package):
            found.setdefault(" ".join(text.split()), (text, []))[1].append(f"{name} ({file})")
    out = ["Rust crates in this release\n\nWhere a crate offers a choice of licenses, it is used under the permissive one. License texts follow the list. Identical texts appear once.\n", "\n".join(listed)]
    for text, names in found.values():
        out.append("-" * 72 + "\n" + "\n".join(names) + "\n\n" + text)
    return "\n\n".join(out) + "\n"
