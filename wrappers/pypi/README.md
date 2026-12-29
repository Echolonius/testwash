# testwash (PyPI wrapper)

Thin stdlib-only Python wrapper that downloads the checksum-verified [`testwash`](https://github.com/Echolonius/testwash) release binary directly from GitHub Releases, caches it under `~/.cache/testwash/`, and forwards all arguments and exit codes (no PyPI account or registry required).

```bash
# Run directly from GitHub via uvx or pipx
uvx --from "git+https://github.com/Echolonius/testwash.git@v0.23.1#subdirectory=wrappers/pypi" testwash --demo
pipx run --spec "git+https://github.com/Echolonius/testwash.git@v0.23.1#subdirectory=wrappers/pypi" testwash --demo

# Or install directly with pip
pip install "git+https://github.com/Echolonius/testwash.git@v0.23.1#subdirectory=wrappers/pypi"
```

Requires Python 3.9+. Verify provenance directly with `gh attestation verify`.
