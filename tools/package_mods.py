"""Build a local mods.json and ZIPs from a folder of ready-to-share mods (Python 3.11+).

Usage: python tools/package_mods.py INPUT NEW_OUTPUT
Only include files you intend to distribute. The tool never uploads anything.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import stat
import tempfile
import tomllib
import zipfile

MIB = 1024 * 1024
ID = re.compile(r"[a-z0-9](?:[a-z0-9_.-]{0,62}[a-z0-9])?")
VERSION = re.compile(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}(?:-[a-zA-Z0-9.-]+)?(?:\+[a-zA-Z0-9.-]+)?")
CODE = {".dll", ".exe", ".so", ".dylib", ".asi", ".com", ".scr", ".bat", ".cmd", ".ps1", ".msi"}
PICTURES = ("preview.png", "preview.jpg", "screenshot.png", "screenshot.jpg", "icon.png", "icon.jpg")


def check(condition, message):
    if not condition:
        raise ValueError(message)


def plain(path):
    attrs = getattr(path.lstat(), "st_file_attributes", 0)
    check(not path.is_symlink() and not attrs & stat.FILE_ATTRIBUTE_REPARSE_POINT, f"Link refused: {path}")
    name = path.name.lower()
    check(name not in (".git", ".env", ".nfsmw-source", ".nfsmw-local-only") and not name.startswith(".env."),
          f"Private file: {path}")
    check(not name.endswith((".", " ")) and not re.search(r'[<>:"/\\|?*\x00-\x1f]', name),
          f"Invalid package name: {path}")


CATEGORIES = "cars traffic police world textures effects sound interface gameplay other".split()
CONTAINERS = {"globalb.bin", "globala.bin", "ingameb.bin", "ingamea.bin", "attributes.bin",
              "globalmemoryfile.bin", "frontb.bin", "fronta.bin", "keep.bin", "vinyls.bin",
              "gameplay.bin", "gameplay.bun", "database.bin", "gameplay.lzc"}


def files(folder):
    plain(folder)
    for path in sorted(folder.iterdir()):
        plain(path)
        if path.is_dir():
            yield from files(path)
            continue
        check(path.is_file(), f"Not a regular file: {path}")
        check(not path.name.lower().endswith(tuple(CODE)) and ".so." not in path.name.lower(), f"Program code: {path}")
        name = path.name.lower()
        check(name not in CONTAINERS and path.suffix.lower() not in {".lzc", ".bun", ".bndl", ".vp6", ".viv", ".big", ".wmv"},
              f"Whole game container: {path}")
        with path.open("rb") as stream:
            header = stream.read(4)
            signatures = {"7f454c46", "feedface", "feedfacf", "cefaedfe", "cffaedfe"}
            check(not header.startswith(b"MZ") and header.hex() not in signatures, f"Program code: {path}")
        yield path


def package(folder, out, release):
    paths = list(files(folder))
    manifest = folder / "mod.toml"
    check(sum(p.name.lower() == "mod.toml" for p in paths) == 1, f"Expected one mod: {folder}")
    check(manifest.stat().st_size <= MIB, f"Large manifest: {folder}")
    doc = tomllib.loads(manifest.read_text(encoding="utf-8-sig"))
    check("library" not in doc, f"Program code: {manifest}")
    mod = doc["mod"]
    key = mod["id"]
    check(key not in {"local.xbox360-vinyls", "local.xbox360-world", "local.xbox360-movies"}
          and mod.get("license") != "LicenseRef-Local-Disc-Only", f"Local disc content: {key}")
    check(ID.fullmatch(key) and ".." not in key, f"Invalid ID: {key}")
    check(VERSION.fullmatch(mod["version"]), f"Invalid version: {key}")
    manager = doc.get("manager", {})
    check(not manager.get("min_game") or VERSION.fullmatch(manager["min_game"]), f"Invalid game version: {key}")
    check("blackbox_modding" in doc.get("api", {}), f"Missing API version: {key}")
    check(set(doc.get("games", {}).get("supported", [])) & {"nfsmw", "*"}, f"Unsupported game: {key}")
    for field in ("name", "license", "description"):
        check(isinstance(mod.get(field), str) and mod[field].strip(), f"Missing [mod] {field}: {key}")
    authors = mod.get("authors")
    check(isinstance(authors, list) and authors and all(isinstance(a, str) and a.strip() for a in authors),
          f"Missing [mod] authors: {key}")
    check(manager.get("category") in CATEGORIES, f"Missing or invalid [manager] category: {key}")
    for path in paths:
        name = path.relative_to(folder).as_posix().lower()
        check(not (name.startswith("files/cars/") and path.suffix.lower() == ".bin"), f"Whole car container: {path}")
    check(len(paths) <= 10_000 and sum(p.stat().st_size for p in paths) <= 1024 * MIB, f"Too large: {key}")
    relative = f"packages/{key}.zip"
    target = out / relative
    with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as bundle:
        for path in paths:
            record = zipfile.ZipInfo(f"{key}/{path.relative_to(folder).as_posix()}")
            record.compress_type = zipfile.ZIP_DEFLATED
            with path.open("rb") as src, bundle.open(record, "w") as dst:
                shutil.copyfileobj(src, dst, MIB)
    size = target.stat().st_size
    maximum = 512 if release else 100
    check(size < maximum * MIB, f"ZIP must be smaller than {maximum} MiB: {key}")
    with target.open("rb") as data:
        checksum = hashlib.file_digest(data, "sha256").hexdigest()
    entry = dict(id=key, name=mod.get("title") or mod["name"], version=mod["version"],
                 category=manager.get("category", "other"), authors=mod.get("authors", []),
                 description=mod.get("description", ""), license=mod.get("license", ""),
                 dependencies=doc.get("dependencies", {}), package=relative, size=size, sha256=checksum)
    if release:
        del entry["package"]
        entry["release"] = {"tag": release, "asset": target.name}
    for table in ("conflicts", "installs", "requires"):
        if table in doc:
            entry[table] = doc[table]
    if "min_game" in manager:
        entry["min_game"] = manager["min_game"]
    for filename in PICTURES:
        image = folder / filename
        if not image.is_file():
            continue
        check(image.stat().st_size <= 4 * MIB, f"Preview exceeds 4 MiB: {image}")
        entry["preview"] = f"previews/{key}{image.suffix}"
        shutil.copyfile(image, out / entry["preview"])
        break
    return entry


def build(source, destination, release=None):
    if release is not None:
        check(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{0,99}", release) and ".." not in release, "Invalid release tag")
    plain(source)
    source = source.resolve()
    destination = destination.resolve()
    check(not destination.exists() and not destination.is_relative_to(source),
          "Choose a new output folder outside the source")
    folders = []
    for folder in sorted(source.iterdir()):
        plain(folder)
        if folder.is_dir() and (folder / "mod.toml").is_file():
            folders.append(folder)
    check(1 <= len(folders) <= 500, "Expected 1 to 500 mod folders")
    destination.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        stage = Path(temp) / "output"
        (stage / "packages").mkdir(parents=True)
        (stage / "previews").mkdir()
        mods = [package(folder, stage, release) for folder in folders]
        check(len({mod["id"] for mod in mods}) == len(mods), "Duplicate mod ID")
        index = json.dumps(dict(format=1, mods=mods), ensure_ascii=False, indent=2) + "\n"
        check(len(index.encode()) <= 2 * MIB, "Index exceeds 2 MiB")
        (stage / "mods.json").write_text(index, encoding="utf-8", newline="\n")
        stage.rename(destination)
    return mods


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--release", metavar="TAG", help="Reference packages as same-repository release assets")
    args = parser.parse_args()
    try:
        for item in build(args.input, args.output, args.release):
            print(item["id"], item["version"], item["size"], "bytes")
    except (ValueError, KeyError, TypeError, OSError) as exc:
        parser.error(str(exc))
