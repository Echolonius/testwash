class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.24.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-macos-arm64.tar.gz"
      sha256 "6ad9364d66f05911aa36d7e8a17c8b20482f3ec20058f64ab7078227fc3f0e74"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-linux-x86_64.tar.gz"
      sha256 "c1d549813c3b32b9a7df8b8fa1cfe383d490d4a0314dc03bb641b41f301929e4"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-linux-aarch64.tar.gz"
      sha256 "69964c1b14e9762a299c0b94dabb28f39d2e0e5f78b58e369b21698ca7c21eff"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
