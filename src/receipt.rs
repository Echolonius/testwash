use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::Config;
use crate::model::Report;

pub const RECEIPT_SCHEMA_VERSION: u32 = 1;
pub const RECEIPT_SIGNING_NAMESPACE: &str = "testwash-receipt";

/// Compute DSSE v1 Pre-Authentication Encoding (PAE) bytes:
/// `"DSSEv1 " + len(type) + " " + type + " " + len(payload) + " " + payload`.
pub fn dsse_pae(payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let header = format!(
        "DSSEv1 {} {} {} ",
        payload_type.len(),
        payload_type,
        payload.len()
    );
    let mut out = Vec::with_capacity(header.len() + payload.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(payload);
    out
}

/// Sign a receipt file offline using an OpenSSH Ed25519 private key (`ssh-keygen -Y sign`).
/// Produces `<receipt_path>.sig` in OpenSSH armored signature format under namespace
/// `testwash-receipt`.
pub fn sign_receipt_ssh(receipt_path: &Path, key_path: &Path) -> Result<PathBuf> {
    let status = Command::new("ssh-keygen")
        .args(["-Y", "sign", "-f"])
        .arg(key_path)
        .args(["-n", RECEIPT_SIGNING_NAMESPACE])
        .arg(receipt_path)
        .stdout(Stdio::null())
        .status()
        .context("failed to run ssh-keygen for receipt signing")?;
    if !status.success() {
        anyhow::bail!("ssh-keygen -Y sign failed with status {status}");
    }
    let mut sig = receipt_path.as_os_str().to_os_string();
    sig.push(".sig");
    Ok(PathBuf::from(sig))
}

/// Verify a receipt file offline against an OpenSSH `allowed_signers` file and signer identity
/// (`ssh-keygen -Y verify`). Returns `Ok(true)` if the signature is cryptographically valid.
pub fn verify_receipt_ssh(
    receipt_path: &Path,
    sig_path: &Path,
    allowed_signers: &Path,
    identity: &str,
) -> Result<bool> {
    let bytes = std::fs::read(receipt_path)
        .with_context(|| format!("failed to read receipt `{}`", receipt_path.display()))?;
    let mut child = Command::new("ssh-keygen")
        .args(["-Y", "verify", "-f"])
        .arg(allowed_signers)
        .args(["-I", identity, "-n", RECEIPT_SIGNING_NAMESPACE, "-s"])
        .arg(sig_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("failed to run ssh-keygen for receipt verification")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&bytes)?;
    }
    let status = child.wait()?;
    Ok(status.success())
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn compress_block(h: &mut [u32; 8], chunk: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
        w[i] = u32::from_be_bytes(*word);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let mut a = h[0];
    let mut b = h[1];
    let mut c = h[2];
    let mut d = h[3];
    let mut e = h[4];
    let mut f = h[5];
    let mut g = h[6];
    let mut hh = h[7];

    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

/// Compute a FIPS 180-4 SHA-256 digest and return lowercase hexadecimal.
///
/// Implemented in pure Rust with streaming block compression (zero message-buffer
/// allocation) to keep `testwash` lightweight and easy to audit even on 64 MiB diffs.
pub fn sha256_hex(input: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let (full_blocks, rem) = input.as_chunks::<64>();
    for chunk in full_blocks {
        compress_block(&mut h, chunk);
    }

    // Pad remainder on the stack (at most 2 blocks = 128 bytes).
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_blocks = if rem.len() < 56 { 1 } else { 2 };
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let len_offset = total_blocks * 64 - 8;
    tail[len_offset..len_offset + 8].copy_from_slice(&bit_len.to_be_bytes());
    for block in tail[..total_blocks * 64].as_chunks::<64>().0 {
        compress_block(&mut h, block);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        for byte in word.to_be_bytes() {
            use std::fmt::Write;
            let _ = write!(&mut out, "{byte:02x}");
        }
    }
    out
}

/// Deterministic, timestamp-free JSON evidence artifact for CI and audit trails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReceipt {
    pub schema_version: u32,
    pub tool: String,
    pub version: String,
    pub profile: String,
    pub policy_sha256: String,
    pub diff_sha256: String,
    pub files_scanned: usize,
    pub errors: usize,
    pub warnings: usize,
    pub suppressed: usize,
    pub baselined: usize,
    pub policy_modified: bool,
    pub policy_weakened: bool,
    pub ci_weakened: bool,
    pub verdict: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy_base_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_sha256: Option<String>,
}

impl VerificationReceipt {
    pub fn from_run(
        config: &Config,
        diff_text: &str,
        report: &Report,
        failed: bool,
    ) -> Result<Self> {
        let canonical_policy = serde_json::to_vec(config)?;
        let policy_modified = report
            .findings
            .iter()
            .any(|f| f.rule_id == "diff/policy-modified");
        let policy_weakened = report
            .findings
            .iter()
            .any(|f| f.rule_id == "diff/policy-weakened");
        let ci_weakened = report.findings.iter().any(|f| f.rule_id.starts_with("ci/"));

        Ok(Self {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: "testwash".to_string(),
            version: report.version.clone(),
            profile: config.active_profile().as_str().to_string(),
            policy_sha256: sha256_hex(&canonical_policy),
            diff_sha256: sha256_hex(diff_text.as_bytes()),
            files_scanned: report.summary.files_scanned,
            errors: report.summary.errors,
            warnings: report.summary.warnings,
            suppressed: report.summary.suppressed,
            baselined: report.summary.baselined,
            policy_modified,
            policy_weakened,
            ci_weakened,
            verdict: if failed { "fail" } else { "pass" }.to_string(),
            policy_base_sha256: None,
            binary_sha256: None,
        })
    }

    pub fn with_policy_base_sha256(mut self, digest: String) -> Self {
        self.policy_base_sha256 = Some(digest);
        self
    }

    pub fn with_binary_sha256(mut self, digest: String) -> Self {
        self.binary_sha256 = Some(digest);
        self
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze_diff_with_config;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Exercise 1-block vs 2-block streaming padding boundary (55, 56, 63, 64, 65 bytes).
        let msg_55 = [b'a'; 55];
        assert_eq!(
            sha256_hex(&msg_55),
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        let msg_56 = [b'a'; 56];
        assert_eq!(
            sha256_hex(&msg_56),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        let msg_64 = [b'a'; 64];
        assert_eq!(
            sha256_hex(&msg_64),
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
        );
        let msg_65 = [b'a'; 65];
        assert_eq!(
            sha256_hex(&msg_65),
            "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0"
        );
    }

    #[test]
    fn receipt_is_deterministic_and_tracks_policy_and_ci_flags() {
        let cfg = Config::default();
        let diff = r#"diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,2 +1,2 @@
-profile = "strict"
+profile = "fast"
diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml
index 1111111..2222222 100644
--- a/.github/workflows/ci.yml
+++ b/.github/workflows/ci.yml
@@ -1,3 +1,4 @@
 jobs:
   test:
     steps:
+      - run: cargo test || true
"#;
        let report = analyze_diff_with_config(diff, &cfg).unwrap();
        let failed = cfg.should_fail(report.summary.errors, report.summary.warnings);
        let r1 = VerificationReceipt::from_run(&cfg, diff, &report, failed).unwrap();
        let r2 = VerificationReceipt::from_run(&cfg, diff, &report, failed).unwrap();

        assert_eq!(r1.to_json_pretty().unwrap(), r2.to_json_pretty().unwrap());
        assert_eq!(r1.schema_version, 1);
        assert_eq!(r1.tool, "testwash");
        assert_eq!(r1.profile, "standard");
        assert!(r1.policy_modified);
        assert!(r1.policy_weakened);
        assert!(r1.ci_weakened);
        assert_eq!(r1.verdict, "fail");
        assert_eq!(r1.diff_sha256, sha256_hex(diff.as_bytes()));
    }

    #[test]
    fn receipt_excludes_non_deterministic_fields_and_sensitive_hashes() {
        let cfg = Config::default();
        let diff_a = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,2 +1,2 @@
-profile = \"strict\"
+profile = \"fast\"
diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml
index 1111111..2222222 100644
--- a/.github/workflows/ci.yml
+++ b/.github/workflows/ci.yml
@@ -1,3 +1,4 @@
 jobs:
   test:
     steps:
+      - run: cargo test || true
";
        let diff_b = "\
diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml
index 1111111..2222222 100644
--- a/.github/workflows/ci.yml
+++ b/.github/workflows/ci.yml
@@ -1,3 +1,4 @@
 jobs:
   test:
     steps:
+      - run: cargo test || true
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,2 +1,2 @@
-profile = \"strict\"
+profile = \"fast\"
";
        let report_a = analyze_diff_with_config(diff_a, &cfg).unwrap();
        let report_b = analyze_diff_with_config(diff_b, &cfg).unwrap();
        let ra = VerificationReceipt::from_run(&cfg, diff_a, &report_a, true).unwrap();
        let rb = VerificationReceipt::from_run(&cfg, diff_b, &report_b, true).unwrap();

        let json = ra.to_json_pretty().unwrap();
        assert!(json.ends_with('\n'));
        let obj: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&json).unwrap();
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "baselined",
                "ci_weakened",
                "diff_sha256",
                "errors",
                "files_scanned",
                "policy_modified",
                "policy_sha256",
                "policy_weakened",
                "profile",
                "schema_version",
                "suppressed",
                "tool",
                "verdict",
                "version",
                "warnings",
            ],
            "unexpected keys (no timestamps/hostnames/paths allowed)"
        );

        // File ordering changes raw diff bytes (so diff_sha256 changes), but counts/flags stay identical.
        assert_ne!(ra.diff_sha256, rb.diff_sha256);
        assert_eq!(ra.policy_sha256, rb.policy_sha256);
        assert_eq!(ra.files_scanned, rb.files_scanned);
        assert_eq!(ra.errors, rb.errors);
        assert_eq!(ra.warnings, rb.warnings);
        assert_eq!(ra.policy_modified, rb.policy_modified);
        assert_eq!(ra.policy_weakened, rb.policy_weakened);
        assert_eq!(ra.ci_weakened, rb.ci_weakened);

        // Changing a policy setting alters policy_sha256 without altering diff_sha256.
        let strict_cfg = Config::from_toml_str("profile = \"strict\"\n").unwrap();
        let strict_report = analyze_diff_with_config(diff_a, &strict_cfg).unwrap();
        let r_strict =
            VerificationReceipt::from_run(&strict_cfg, diff_a, &strict_report, true).unwrap();
        assert_ne!(ra.policy_sha256, r_strict.policy_sha256);
        assert_eq!(ra.diff_sha256, r_strict.diff_sha256);

        // Changing verdict alters output without changing either hash.
        let r_pass = VerificationReceipt::from_run(&cfg, diff_a, &report_a, false).unwrap();
        assert_eq!(r_pass.verdict, "pass");
        assert_eq!(ra.policy_sha256, r_pass.policy_sha256);
        assert_eq!(ra.diff_sha256, r_pass.diff_sha256);
    }

    #[test]
    fn dsse_pae_matches_spec_encoding() {
        let pae = dsse_pae("application/vnd.testwash.receipt+json", b"{\"ok\":true}");
        assert_eq!(
            pae,
            b"DSSEv1 37 application/vnd.testwash.receipt+json 11 {\"ok\":true}"
        );
    }
}
