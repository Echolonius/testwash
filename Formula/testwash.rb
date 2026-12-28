class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.17.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.0/testwash-macos-arm64.tar.gz"
      sha256 "8de9b02246596dafa45da16e35d5ec1c2ec31d1b0e7fadfc676087fb4dee4e3e"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.0/testwash-linux-x86_64.tar.gz"
      sha256 "c987a0d8e9bfe1cb8015d77c63d878d554acbb1fc6f3fda66c26f1c54bf67f3b"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.0/testwash-linux-aarch64.tar.gz"
      sha256 "f086bfb0a32f61343dd0c34b68b0ff03c477e9197fc1babfa7b5d0188689d45c"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
