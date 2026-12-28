class Testwash < Formula
  desc "Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter"
  homepage "https://echolonius.github.io/testwash/"
  version "0.17.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.1/testwash-macos-arm64.tar.gz"
      sha256 "4a319c00bf61c392f64c0f361d25cd463f637a57f0b882708942c6311b101b54"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.1/testwash-linux-x86_64.tar.gz"
      sha256 "95d736719275fb74ec9f4d94f6944e932eafea46ca06b13adb486ee62ee8daa2"
    end
    on_arm do
      url "https://github.com/Echolonius/testwash/releases/download/v0.17.1/testwash-linux-aarch64.tar.gz"
      sha256 "852aadd719db12b1791f51b89daf617fced3f87364d10583dc1b4f35e8e1f791"
    end
  end

  def install
    bin.install "testwash"
  end

  test do
    assert_match "testwash", shell_output("#{bin}/testwash --demo 2>&1", 1)
  end
end
