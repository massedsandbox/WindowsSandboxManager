"""Generate the tiny launcher manifest from public catalog metadata."""
import argparse
import json
from pathlib import Path
import re
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
IDS = {"win10", "win11", "win11-21h2"}
GIB = 1024 ** 3

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    catalog = json.loads((ROOT / "catalog/images.json").read_text(encoding="utf-8"))
    if catalog.get("schema") != "wsm-image-catalog-1":
        raise ValueError("Invalid catalog schema")
    entries = catalog["images"]
    if len(entries) != len(IDS) or {e["id"] for e in entries} != IDS:
        raise ValueError("Catalog must contain exactly the supported profiles")
    for e in entries:
        if e["architecture"] != "x64" or e["hyperv_generation"] != 2:
            raise ValueError("Only Gen 2 x64 images supported")
        fields = ["WSM-PUBLIC-CATALOG-1", e["id"], "x64", "2"]
        image = e["ready_vhdx"]
        if image is None:
            fields.append("unavailable")
        else:
            url, size, sha = image["url"], image["bytes"], image["sha256"]
            parsed = urlsplit(url)
            if (not url.startswith("https://") or not re.fullmatch(r"[A-Za-z0-9.-]+", parsed.netloc)
                    or "." not in parsed.netloc or not parsed.path or "?" in url
                    or "#" in url or "\\" in url or any(ord(c) < 33 or ord(c) > 126 for c in url)
                    or len(url) > 4096):
                raise ValueError("Use a stable direct HTTPS DNS URL without credentials or query")
            if type(size) is not int or not 1024**2 <= size <= 128*GIB or not re.fullmatch(r"[0-9a-fA-F]{64}", sha):
                raise ValueError("Invalid byte count or SHA-256")
            fields.extend(["ready", str(size), url, sha.lower()])
        data = ("\n".join(fields) + "\n").encode("utf-8")
        path = ROOT / "docs/catalog" / (e["id"] + ".txt")
        if args.check:
            if not path.is_file() or path.read_text(encoding="utf-8") != data.decode("utf-8"):
                raise ValueError(f"Stale manifest: {path}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

if __name__ == "__main__":
    main()
