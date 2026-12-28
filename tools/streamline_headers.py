"""Stage only the Streamline headers used by the native Windows build."""

import hashlib
import json
from pathlib import Path
import re
import sys
import tempfile
from urllib.request import HTTPRedirectHandler, build_opener
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[1]
PINS = ROOT / "crates/nfsmw-launcher/src/vendor/pins.json"
SDK = json.loads(PINS.read_text(encoding="utf-8"))["streamline"]


class ReleaseRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if req.full_url != SDK["url"] or not newurl.startswith("https://release-assets.githubusercontent.com/"):
            raise ValueError("Unexpected SDK redirect")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def stage(stream, root):
    digest = hashlib.sha256()
    remaining = SDK["size"]
    with tempfile.TemporaryFile() as tmp:
        while remaining:
            block = stream.read(min(remaining, 1024 * 1024))
            if not block:
                raise ValueError("Truncated SDK archive")
            digest.update(block)
            tmp.write(block)
            remaining -= len(block)
        if stream.read(1) or digest.hexdigest() != SDK["sha256"]:
            raise ValueError("SDK did not match the pinned release")
        include = root / "include"
        include.mkdir(parents=True, exist_ok=False)
        with ZipFile(tmp) as archive:
            for name in archive.namelist():
                if name == "include/sl_nvperf.h" or not re.fullmatch(r"include/sl[a-z0-9_]*\.h", name):
                    continue
                with (root / name).open("xb") as target:
                    target.write(archive.read(name))
        if not (include / "sl.h").is_file():
            raise ValueError("Streamline headers missing")


if __name__ == "__main__":
    with build_opener(ReleaseRedirect()).open(SDK["url"], timeout=180) as response:
        stage(response, Path(sys.argv[1]))
