class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.24.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-macos-arm64.tar.gz"
      sha256 "fb9546b15be9ee3cef6bf81981e800f192862b39958e2d709a0ed5a5cc5519c6"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-linux-x86_64.tar.gz"
      sha256 "bd61edc8bcbbd7a5f8c4386956ebb553259f9a3f41a3d51be7390027e962e27e"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.24.0/testwash-linux-aarch64.tar.gz"
      sha256 "b52fdbfb5161f2bb83fb830af1171fe09681734e9d902b5dbb18cedc4e019e7f"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
