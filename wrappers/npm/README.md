# testwash (npm wrapper)

Thin zero-dependency Node wrapper that downloads the checksum-verified [`testwash`](https://github.com/Echolonius/testwash) release binary directly from GitHub Releases, caches it under `~/.cache/testwash/`, and forwards all arguments and exit codes (no npmjs.com account or registry required).

```bash
# Run directly from GitHub
npx github:Echolonius/testwash#v0.23.1 --demo

# Or add as a devDependency from GitHub
npm install -D github:Echolonius/testwash#v0.23.1
```

Requires Node 18+. Verify provenance directly with `gh attestation verify`.
