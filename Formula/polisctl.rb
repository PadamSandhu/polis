# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0

class Polisctl < Formula
  desc "polisctl: identity, trust and credential operations for POLIS."
  homepage "https://github.com/a2aproject/polis"
  version "0.2.1"
  license "Apache-2.0"
  head "https://github.com/a2aproject/polis.git", branch: "main"

  on_macos do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.1/polisctl-v0.2.1-aarch64-apple-darwin.tar.gz"
      sha256 "b8ce4cdb0703c4906b754a0605281001bdd447b6e18cab0a0f89c5b466d8d301"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.1/polisctl-v0.2.1-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "2dcd64da024e1ed096d5eb2d3aa5158a0034dfbe7faed92e5337ee38ea291c5f"
    end

    on_intel do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.1/polisctl-v0.2.1-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a695b87f4159924631a4dfd81082025a71717011a527364594ce0e66dc891f4d"
    end
  end

  def install
    bin.install "polisctl"
  end

  test do
    assert_match "polisctl", shell_output("#{bin}/polisctl --help")
  end
end
