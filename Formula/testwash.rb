class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.23.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.23.1/testwash-macos-arm64.tar.gz"
      sha256 "dddf769945d159e8b5678190b69e71e0a1e46ab0f21dec81184b6717fbeeef14"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.23.1/testwash-linux-x86_64.tar.gz"
      sha256 "e483ba7d0c2303d6d5bfcc25cfe09b41af2f7c00d0141d8b56875234c9304a00"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.23.1/testwash-linux-aarch64.tar.gz"
      sha256 "68523061bf3fc4e8bd8bc7c2d4da81d95605a05dd43ad872fe9e6603a04fb6ae"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
