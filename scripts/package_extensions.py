#!/usr/bin/env python3
"""Stage ready-to-load Chromium (.crx + folder) and Firefox (.xpi + folder) extensions on any desktop OS."""
import argparse
import json
from pathlib import Path
import shutil
import zipfile

from pack_crx import pack_crx3
from sign_firefox import sign_firefox


def stage_extensions(repo, destination):
    source = repo / "browser-extension"
    # Tests, their fixtures and the Firefox build script are not part of the
    # extension; offscreen.* is Chrome-only (Firefox runs that in its
    # background page).
    ignore = shutil.ignore_patterns("*.test.js", "*.md", "testdata", "*.ps1")
    chrome = destination / "browser-extension"
    firefox = destination / "browser-extension-firefox"
    for folder in [chrome, firefox]:
        shutil.copytree(source, folder, ignore=ignore, dirs_exist_ok=True)
    shutil.copy2(source / "manifest-firefox.json", firefox / "manifest.json")
    (chrome / "manifest-firefox.json").unlink(missing_ok=True)
    (firefox / "manifest-firefox.json").unlink(missing_ok=True)
    for chrome_only in ["offscreen.html", "offscreen.js"]:
        (firefox / chrome_only).unlink(missing_ok=True)

    version = json.loads((firefox / "manifest.json").read_text(encoding="utf-8"))["version"]
    xpi = destination / f"CXDownloader-Firefox-{version}.xpi"
    with zipfile.ZipFile(xpi, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(firefox.rglob("*")):
            if f.is_file():
                z.write(f, f.relative_to(firefox))
    # Upgrade to Mozilla-signed permanent unlisted .xpi when AMO credentials are provided.
    try:
        sign_firefox(firefox, xpi)
    except Exception as exc:
        print(f"Warning: Mozilla AMO signing skipped ({exc}); keeping unsigned XPI.")

    # Pack drag-and-drop CRX3 package for Chrome/Edge/Brave/Opera/Vivaldi.
    crx = destination / f"CXDownloader-Extension-Chrome-Edge-{version}.crx"
    try:
        pack_crx3(chrome, crx)
        shutil.copy2(crx, destination / "CXDownloader-Extension.crx")
    except Exception as exc:
        print(f"Warning: CRX3 packing skipped ({exc}).")
    shutil.copy2(xpi, destination / "CXDownloader-Firefox.xpi")
    return chrome, firefox, xpi


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=Path("dist/extensions"))
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    for path in stage_extensions(Path(__file__).resolve().parents[1], args.output):
        print(path.resolve())
