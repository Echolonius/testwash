class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.21.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.21.0/testwash-macos-arm64.tar.gz"
      sha256 "9aff6c703e6236b5b6884104e8080bc74508730baa679aa3ec3e42bf08b5aaf7"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.21.0/testwash-linux-x86_64.tar.gz"
      sha256 "6159b22402ec75918bbb5051713c4caf8c4214a5d330f0ad74cd0d1cbcd40279"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.21.0/testwash-linux-aarch64.tar.gz"
      sha256 "f4ef06276c5011ef2699dbe6c0a66908fde228e26b10a42367cff77e7d82b73e"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
