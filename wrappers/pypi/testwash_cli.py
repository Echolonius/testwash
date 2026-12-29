"""Thin stdlib-only PyPI wrapper for the checksum-verified testwash release binary."""

from __future__ import annotations

import hashlib
import importlib.metadata
import os
import pathlib
import platform
import subprocess
import sys
import tarfile
import urllib.request
import zipfile

REPO = "Echolonius/testwash"
try:
    DEFAULT_VERSION = importlib.metadata.version("testwash")
except importlib.metadata.PackageNotFoundError:
    DEFAULT_VERSION = "0.23.1"


def resolve_asset() -> tuple[str, str]:
    sysname = platform.system().lower()
    mach = platform.machine().lower()
    if sysname == "linux" and mach in ("x86_64", "amd64"):
        return ("testwash-linux-x86_64.tar.gz", "testwash")
    if sysname == "linux" and mach in ("aarch64", "arm64"):
        return ("testwash-linux-aarch64.tar.gz", "testwash")
    if sysname == "darwin" and mach in ("arm64", "aarch64"):
        return ("testwash-macos-arm64.tar.gz", "testwash")
    if sysname == "windows" and mach in ("amd64", "x86_64"):
        return ("testwash-windows-x86_64.zip", "testwash.exe")
    raise RuntimeError(f"Unsupported platform/arch for prebuilt testwash binary: {sysname}/{mach}")


def _fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "testwash-pypi-wrapper"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.read()


def _parse_checksum(sums_text: str, asset_name: str) -> str | None:
    for line in sums_text.splitlines():
        parts = line.strip().split()
        if len(parts) == 2 and parts[1] == asset_name and len(parts[0]) == 64:
            return parts[0].lower()
    return None


def ensure_binary(version: str) -> pathlib.Path:
    asset_name, bin_name = resolve_asset()
    cache_dir = pathlib.Path.home() / ".cache" / "testwash" / f"v{version}"
    bin_path = cache_dir / bin_name
    if bin_path.is_file():
        return bin_path

    base = f"https://github.com/{REPO}/releases/download/v{version}"
    archive_bytes = _fetch(f"{base}/{asset_name}")
    sums_text = _fetch(f"{base}/SHA256SUMS.txt").decode("utf-8")

    expected = _parse_checksum(sums_text, asset_name)
    if not expected:
        raise RuntimeError(f"Checksum for {asset_name} not found in SHA256SUMS.txt")
    actual = hashlib.sha256(archive_bytes).hexdigest()
    if actual != expected:
        raise RuntimeError(f"SHA-256 mismatch for {asset_name}: expected {expected}, got {actual}")

    cache_dir.mkdir(parents=True, exist_ok=True)
    archive_path = cache_dir / asset_name
    archive_path.write_bytes(archive_bytes)
    try:
        if asset_name.endswith(".zip"):
            with zipfile.ZipFile(archive_path) as zf:
                zf.extractall(cache_dir)
        else:
            with tarfile.open(archive_path, "r:gz") as tf:
                if sys.version_info >= (3, 12):
                    tf.extractall(cache_dir, filter="data")
                else:
                    root = cache_dir.resolve()
                    for m in tf.getmembers():
                        dest = (root / m.name).resolve()
                        if not (m.isfile() and str(dest).startswith(str(root) + os.sep)):
                            raise RuntimeError(f"Refusing unsafe tar entry: {m.name}")
                    tf.extractall(cache_dir)
    finally:
        archive_path.unlink(missing_ok=True)

    if os.name != "nt":
        bin_path.chmod(0o755)
    return bin_path


def main() -> int:
    version = os.environ.get("TESTWASH_VERSION", DEFAULT_VERSION)
    try:
        bin_path = ensure_binary(version)
    except Exception as exc:
        print(f"testwash wrapper error: {exc}", file=sys.stderr)
        return 2
    proc = subprocess.run([str(bin_path), *sys.argv[1:]])
    return proc.returncode


if __name__ == "__main__":
    raise SystemExit(main())
