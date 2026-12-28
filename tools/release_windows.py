"""Create the flat Windows release archive. No files are discovered by globbing."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import tempfile
import zipfile

try:
    from tools import third_party_notices
except ImportError:  # Run as a script.
    import third_party_notices


ROOT = Path(__file__).resolve().parents[1]
PROGRAMS = ("nfsmw.exe", "nfsmw-launcher.exe")
LICENSES = ("LICENSE-MIT", "LICENSE-APACHE")
FONTS = ("OFL-saira.txt", "OFL-saira-stencil-one.txt")
LIMIT = 512 * 1024 * 1024
ARCHIVE = "nfsmw-windows-x64.zip"
# Import names of the Visual C++ runtime, which a clean Windows does not have.
RUNTIME = re.compile(rb"(?:vcruntime|msvcp)[0-9a-z_]*\.dll\0", re.IGNORECASE)


def check_tag(tag):
    if not re.fullmatch(r"v(?:0|[1-9][0-9]{0,8})(?:\.(?:0|[1-9][0-9]{0,8})){2}", tag):
        raise ValueError("Expected a stable version tag like v1.2.3")


def build(binary_dir, output, tag, revision, crates):
    check_tag(tag)
    if not re.fullmatch("[0-9a-f]{40}", revision):
        raise ValueError("Expected a full Git revision")
    output.mkdir(parents=True, exist_ok=True)
    package = output / ARCHIVE
    if package.exists():
        raise FileExistsError(package)
    notice = (ROOT / "NOTICE").read_bytes()
    notice += b"\n\n" + (ROOT / "docs/streamline-header-notice.md").read_bytes()
    for name in FONTS:
        notice += b"\n\n" + (ROOT / "assets/fonts" / name).read_bytes()
    notice += b"\n\n" + crates.encode()
    for name in PROGRAMS:
        if RUNTIME.search((binary_dir / name).read_bytes()):
            raise ValueError(f"{name} needs the Visual C++ runtime: build it with +crt-static")
    files = []
    total = 0
    with tempfile.TemporaryDirectory(dir=output) as temp:
        tmp = Path(temp)
        (tmp / "NOTICE").write_bytes(notice)
        sources = [binary_dir / name for name in PROGRAMS]
        sources.extend(ROOT / name for name in LICENSES)
        sources.append(tmp / "NOTICE")
        with zipfile.ZipFile(tmp / ARCHIVE, "x", zipfile.ZIP_DEFLATED) as archive:
            for path in sources:
                size = path.stat().st_size
                total += size
                if path.is_symlink() or not path.is_file() or not 0 < size <= LIMIT or total > LIMIT * 2:
                    raise ValueError(f"Invalid release file {path.name}")
                with path.open("rb") as stream:
                    digest = hashlib.file_digest(stream, "sha256").hexdigest()
                files.append({"name": path.name, "size": size, "sha256": digest})
                archive.write(path, path.name)
            manifest = {"version": tag[1:], "revision": revision, "files": files}
            archive.writestr("release.json", json.dumps(manifest, indent=2) + "\n")
        if (tmp / ARCHIVE).stat().st_size > LIMIT:
            raise ValueError("Release exceeds the launcher download limit")
        with zipfile.ZipFile(tmp / ARCHIVE) as archive:
            for item in files:
                with archive.open(item["name"]) as member:
                    if hashlib.file_digest(member, "sha256").hexdigest() != item["sha256"]:
                        raise ValueError("The package changed while it was being written")
        (tmp / ARCHIVE).rename(package)
    return package


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=Path("target/release"))
    parser.add_argument("--out", type=Path, default=Path("dist"))
    parser.add_argument("--tag", required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    crates = third_party_notices.notices(third_party_notices.metadata())
    print(build(args.bin, args.out, args.tag, args.revision, crates))
