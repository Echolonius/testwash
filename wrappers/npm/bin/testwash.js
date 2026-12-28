#!/usr/bin/env node
"use strict";

const crypto = require("node:crypto");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const REPO = "Echolonius/testwash";
const pkg = require("../package.json");
const VERSION = process.env.TESTWASH_VERSION || pkg.version;

function resolveAsset() {
  const plat = process.platform;
  const arch = process.arch;
  if (plat === "linux" && arch === "x64") return { name: "testwash-linux-x86_64.tar.gz", bin: "testwash" };
  if (plat === "linux" && arch === "arm64") return { name: "testwash-linux-aarch64.tar.gz", bin: "testwash" };
  if (plat === "darwin" && arch === "arm64") return { name: "testwash-macos-arm64.tar.gz", bin: "testwash" };
  if (plat === "win32" && arch === "x64") return { name: "testwash-windows-x86_64.zip", bin: "testwash.exe" };
  throw new Error(`Unsupported platform/arch for prebuilt testwash binary: ${plat}/${arch}`);
}

function fetchBuffer(url, redirects = 0) {
  if (redirects > 5) return Promise.reject(new Error("Too many redirects"));
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    return Promise.reject(new Error(`Invalid download URL: ${url}`));
  }
  if (parsed.protocol !== "https:") {
    return Promise.reject(new Error(`Refusing non-HTTPS URL: ${url}`));
  }
  return new Promise((resolve, reject) => {
    https
      .get(parsed, { headers: { "User-Agent": "testwash-npm-wrapper" } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          const nextUrl = new URL(res.headers.location, parsed).toString();
          resolve(fetchBuffer(nextUrl, redirects + 1));
          return;
        }
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} fetching ${url}`));
          return;
        }
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => resolve(Buffer.concat(chunks)));
      })
      .on("error", reject);
  });
}

function parseChecksum(sumsText, assetName) {
  for (const line of sumsText.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const [hash, file] = trimmed.split(/\s+/);
    if (file === assetName && /^[a-f0-9]{64}$/i.test(hash)) return hash.toLowerCase();
  }
  return null;
}

async function ensureBinary() {
  const { name, bin } = resolveAsset();
  const cacheDir = path.join(os.homedir(), ".cache", "testwash", `v${VERSION}`);
  const binPath = path.join(cacheDir, bin);
  if (fs.existsSync(binPath)) return binPath;

  const baseUrl = `https://github.com/${REPO}/releases/download/v${VERSION}`;
  const [archiveBuf, sumsBuf] = await Promise.all([
    fetchBuffer(`${baseUrl}/${name}`),
    fetchBuffer(`${baseUrl}/SHA256SUMS.txt`),
  ]);

  const expected = parseChecksum(sumsBuf.toString("utf8"), name);
  if (!expected) {
    throw new Error(`Checksum for ${name} not found in SHA256SUMS.txt`);
  }
  const actual = crypto.createHash("sha256").update(archiveBuf).digest("hex");
  if (actual !== expected) {
    throw new Error(`SHA-256 mismatch for ${name}: expected ${expected}, got ${actual}`);
  }

  fs.mkdirSync(cacheDir, { recursive: true });
  const archivePath = path.join(cacheDir, name);
  fs.writeFileSync(archivePath, archiveBuf);

  const psQuote = (s) => `'${s.replace(/'/g, "''")}'`;
  const extract = name.endsWith(".zip")
    ? spawnSync("powershell", ["-NoProfile", "-Command", `Expand-Archive -LiteralPath ${psQuote(archivePath)} -DestinationPath ${psQuote(cacheDir)} -Force`], { stdio: "inherit" })
    : spawnSync("tar", ["-xzf", archivePath, "-C", cacheDir], { stdio: "inherit" });
  fs.rmSync(archivePath, { force: true });
  if (extract.status !== 0) {
    throw new Error(`Failed to extract ${name} (exit ${extract.status})`);
  }
  const resolvedRoot = path.resolve(cacheDir) + path.sep;
  if (!path.resolve(binPath).startsWith(resolvedRoot) || !fs.existsSync(binPath)) {
    throw new Error(`Extracted binary missing or outside cache directory: ${binPath}`);
  }
  if (process.platform !== "win32") {
    fs.chmodSync(binPath, 0o755);
  }
  return binPath;
}

ensureBinary()
  .then((binPath) => {
    const res = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
    process.exit(res.status === null ? 2 : res.status);
  })
  .catch((err) => {
    console.error(`testwash wrapper error: ${err.message}`);
    process.exit(2);
  });
