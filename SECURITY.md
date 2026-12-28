# Security Policy

`testwash` is designed to be safe by default: a single standalone binary with zero runtime dependencies, zero network access, zero LLM calls, and zero execution of repository code.

## Supported Versions

Security and bypass fixes are published on the latest minor release line:

| Version | Supported |
| ------- | --------- |
| `0.19.x` | Yes |
| `< 0.19` | Upgrade to latest |

## Reporting a Vulnerability

Please report security issues, diff-parser bypasses, or false-negative evasions privately through [**GitHub Security Advisories**](https://github.com/Echolonius/testwash/security/advisories/new):

1. Open the repository's **Security** tab on GitHub.
2. Click **Report a vulnerability**.
3. Include a minimal unified diff reproducer (if applicable), the `testwash --version` output, and expected vs actual behavior.

Please do **not** open a public issue for unpatched security vulnerabilities or CI-gate bypasses.

## Supply-Chain & Binary Verification

Every release archive (`testwash-*.tar.gz`, `testwash-*.zip`) and `SHA256SUMS.txt` is built in GitHub Actions and signed with GitHub Build Provenance Attestations (Sigstore):

```bash
gh attestation verify testwash-linux-x86_64.tar.gz --repo Echolonius/testwash
```

You can also inspect [`TRANSPARENCY.md`](TRANSPARENCY.md) for a complete source-level audit map of every guarantee (dependencies, external process calls, input limits, and HTML CSP).
