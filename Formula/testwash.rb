class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.25.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.25.0/testwash-macos-arm64.tar.gz"
      sha256 "1978e233ef6bc14c8f4ca7632e2cda10a9516d4a3da69cf99744507793cff49c"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.25.0/testwash-linux-x86_64.tar.gz"
      sha256 "9658fdcbdb47dd6c610289608bb9b8f6d77aa3642270856a324b6f284de6598e"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.25.0/testwash-linux-aarch64.tar.gz"
      sha256 "747e4730e6231a0dff32d9d8cd821136a1e9aaa38654837687cb78e47256113f"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
