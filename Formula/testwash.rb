class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.18.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.18.0/testwash-macos-arm64.tar.gz"
      sha256 "65ecf8fba5c2822dcf9125ab767c56043785457333b9d171e5e3883b19840a7f"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.18.0/testwash-linux-x86_64.tar.gz"
      sha256 "15ddad0b61abd47d73f54927f1ef667f4a47a226b04caccd3e89b9a130823fa8"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.18.0/testwash-linux-aarch64.tar.gz"
      sha256 "cf35f7db3733ccb58ce24eff94c99b36ecccbed6ddf8f1dc555be64e07d62fe7"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
