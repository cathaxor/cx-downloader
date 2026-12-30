#!/usr/bin/env python3
"""Sign a staged Firefox MV3 extension as a permanent unlisted .xpi via Mozilla AMO.

Requires `AMO_JWT_ISSUER` and `AMO_JWT_SECRET` environment variables (free keys
from https://addons.mozilla.org/developers/addon/api/key/) plus Node.js / npx.
When credentials are not configured, exits 0 without error so local and CI builds
continue seamlessly with the standard unsigned .xpi.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile


def is_signed_xpi(xpi_path: Path) -> bool:
    if not xpi_path.is_file():
        return False
    try:
        with zipfile.ZipFile(xpi_path, "r") as zf:
            names = {n.lower() for n in zf.namelist()}
            return "meta-inf/mozilla.rsa" in names or "meta-inf/zigbert.rsa" in names
    except Exception:
        return False


def sign_firefox(source_dir: Path, out_xpi: Path) -> bool:
    issuer = os.environ.get("AMO_JWT_ISSUER", "").strip()
    secret = os.environ.get("AMO_JWT_SECRET", "").strip()
    if not issuer or not secret:
        print("AMO_JWT_ISSUER / AMO_JWT_SECRET not set — skipping Mozilla unlisted signing (keeping unsigned .xpi).")
        return False

    npx = shutil.which("npx") or shutil.which("npx.cmd")
    if not npx:
        print("npx not found — skipping Mozilla unlisted signing.")
        return False

    with tempfile.TemporaryDirectory(prefix="cx-amo-sign-") as td:
        artifacts = Path(td)
        cmd = [
            npx,
            "--yes",
            "web-ext@latest",
            "sign",
            "--channel=unlisted",
            f"--source-dir={source_dir}",
            f"--artifacts-dir={artifacts}",
            f"--api-key={issuer}",
            f"--api-secret={secret}",
        ]
        print("Signing Firefox extension via Mozilla AMO (unlisted permanent channel)...")
        proc = subprocess.run(cmd, check=False)
        signed = sorted(artifacts.glob("*.xpi"))
        if proc.returncode != 0 or not signed:
            raise RuntimeError(f"Mozilla AMO signing failed (exit {proc.returncode})")
        best = signed[-1]
        if not is_signed_xpi(best):
            raise RuntimeError("Signed .xpi is missing META-INF/mozilla.rsa signature")
        out_xpi.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(best, out_xpi)
        print(f"Created Mozilla-signed permanent Firefox XPI: {out_xpi.resolve()} ({out_xpi.stat().st_size} bytes)")
        return True


def main() -> None:
    parser = argparse.ArgumentParser(description="Sign Firefox extension via Mozilla AMO unlisted channel")
    parser.add_argument("source", type=Path, help="Staged Firefox extension directory")
    parser.add_argument("output", type=Path, help="Output signed .xpi path")
    args = parser.parse_args()
    sign_firefox(args.source, args.output)


if __name__ == "__main__":
    main()
