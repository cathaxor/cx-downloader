#!/usr/bin/env python3
"""Pack a Chromium extension directory into a spec-compliant CRX3 (.crx) package.

Uses only Python stdlib + OpenSSL CLI (ships with Git for Windows, macOS, and Linux).
Never writes private keys inside the repository: provide `--key <pem>`, set
`CRX_PRIVATE_KEY_PEM` in the environment, or omit both to use an ephemeral key
(the app reads the CRX3 extension ID directly from the .crx header so native
messaging works automatically regardless of which key signed it).
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import zipfile

CRX3_MAGIC = b"Cr24"
CRX3_SIGNED_DATA_PREFIX = b"CRX3 SignedData\x00"


def find_openssl() -> str:
    found = shutil.which("openssl")
    if found:
        return found
    for cand in (
        r"C:\Program Files\Git\usr\bin\openssl.exe",
        r"C:\Program Files\Git\mingw64\bin\openssl.exe",
        r"C:\Program Files (x86)\Git\usr\bin\openssl.exe",
    ):
        if Path(cand).is_file():
            return cand
    raise RuntimeError("openssl CLI not found on PATH or in Git for Windows")


def encode_varint(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def pb_bytes(field_no: int, data: bytes) -> bytes:
    tag = (field_no << 3) | 2
    return encode_varint(tag) + encode_varint(len(data)) + data


def crx_id_to_ext_id(crx_id: bytes) -> str:
    assert len(crx_id) == 16
    chars = []
    for byte in crx_id:
        chars.append(chr(ord("a") + (byte >> 4)))
        chars.append(chr(ord("a") + (byte & 0x0F)))
    return "".join(chars)


def zip_extension_dir(ext_dir: Path) -> bytes:
    """Create a deterministic ZIP of `ext_dir`, stripping `key` from manifest.json
    (Chromium CRX3 derives the extension ID from the CRX3 signing public key)."""
    ignore_files = {"manifest-firefox.json"}
    with tempfile.NamedTemporaryFile(suffix=".zip", delete=False) as tf:
        tmp_zip = Path(tf.name)
    try:
        with zipfile.ZipFile(tmp_zip, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            for item in sorted(ext_dir.rglob("*")):
                if not item.is_file():
                    continue
                rel = item.relative_to(ext_dir)
                rel_posix = rel.as_posix()
                if item.name in ignore_files or item.name.endswith(".test.js") or item.name.endswith(".ps1") or item.name.endswith(".md"):
                    continue
                if "testdata" in rel.parts:
                    continue
                if rel_posix == "manifest.json":
                    manifest = json.loads(item.read_text(encoding="utf-8"))
                    manifest.pop("key", None)
                    payload = json.dumps(manifest, indent=2, ensure_ascii=False).encode("utf-8")
                    zi = zipfile.ZipInfo(rel_posix, date_time=(2026, 1, 1, 0, 0, 0))
                    zi.compress_type = zipfile.ZIP_DEFLATED
                    zf.writestr(zi, payload)
                else:
                    zi = zipfile.ZipInfo(rel_posix, date_time=(2026, 1, 1, 0, 0, 0))
                    zi.compress_type = zipfile.ZIP_DEFLATED
                    zf.writestr(zi, item.read_bytes())
        return tmp_zip.read_bytes()
    finally:
        tmp_zip.unlink(missing_ok=True)


def pack_crx3(ext_dir: Path, out_crx: Path, key_path: Path | None = None) -> str:
    openssl = find_openssl()
    zip_bytes = zip_extension_dir(ext_dir)

    with tempfile.TemporaryDirectory(prefix="cx-crx3-") as td:
        tmp = Path(td)
        pem_path = tmp / "key.pem"
        env_pem = os.environ.get("CRX_PRIVATE_KEY_PEM", "").strip()
        if key_path and key_path.is_file():
            shutil.copy2(key_path, pem_path)
        elif env_pem:
            pem_path.write_text(env_pem + "\n", encoding="utf-8")
        else:
            subprocess.run(
                [openssl, "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(pem_path)],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
            )

        # Export SubjectPublicKeyInfo DER
        pub_der_path = tmp / "pub.der"
        subprocess.run(
            [openssl, "pkey", "-in", str(pem_path), "-pubout", "-outform", "DER", "-out", str(pub_der_path)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        pub_der = pub_der_path.read_bytes()
        crx_id = hashlib.sha256(pub_der).digest()[:16]
        ext_id = crx_id_to_ext_id(crx_id)

        # SignedData { crx_id = 1 }
        signed_header_data = pb_bytes(1, crx_id)

        # Build exact bytes signed by RSA-SHA256
        to_sign_path = tmp / "to_sign.bin"
        sig_path = tmp / "sig.bin"
        to_sign_path.write_bytes(
            CRX3_SIGNED_DATA_PREFIX
            + struct.pack("<I", len(signed_header_data))
            + signed_header_data
            + zip_bytes
        )
        subprocess.run(
            [openssl, "dgst", "-sha256", "-sign", str(pem_path), "-out", str(sig_path), str(to_sign_path)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        signature = sig_path.read_bytes()

        # Verify signature immediately with public key
        pub_pem_path = tmp / "pub.pem"
        subprocess.run(
            [openssl, "pkey", "-in", str(pem_path), "-pubout", "-out", str(pub_pem_path)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        subprocess.run(
            [openssl, "dgst", "-sha256", "-verify", str(pub_pem_path), "-signature", str(sig_path), str(to_sign_path)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )

        # AsymmetricKeyProof { public_key = 1, signature = 2 }
        proof = pb_bytes(1, pub_der) + pb_bytes(2, signature)
        # CrxFileHeader { sha256_with_rsa = 2, signed_header_data = 10000 }
        header = pb_bytes(2, proof) + pb_bytes(10000, signed_header_data)

        out_crx.parent.mkdir(parents=True, exist_ok=True)
        out_crx.write_bytes(CRX3_MAGIC + struct.pack("<II", 3, len(header)) + header + zip_bytes)
        return ext_id


def main() -> None:
    parser = argparse.ArgumentParser(description="Pack a Chromium extension directory as CRX3 (.crx)")
    parser.add_argument("source", type=Path, help="Staged Chromium extension directory")
    parser.add_argument("output", type=Path, help="Output .crx file path")
    parser.add_argument("--key", type=Path, default=None, help="Optional RSA-2048 PEM private key path")
    parser.add_argument("--id-out", type=Path, default=None, help="Optional file to write the 32-char extension ID")
    args = parser.parse_args()

    ext_id = pack_crx3(args.source, args.output, args.key)
    if args.id_out:
        args.id_out.parent.mkdir(parents=True, exist_ok=True)
        args.id_out.write_text(ext_id + "\n", encoding="utf-8")
    print(f"Packed CRX3: {args.output.resolve()} ({args.output.stat().st_size} bytes, id={ext_id})")


if __name__ == "__main__":
    main()
