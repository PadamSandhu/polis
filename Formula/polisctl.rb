# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0

class Polisctl < Formula
  desc "polisctl: identity, trust and credential operations for POLIS."
  homepage "https://github.com/a2aproject/polis"
  version "0.2.3"
  license "Apache-2.0"
  head "https://github.com/a2aproject/polis.git", branch: "main"

  on_macos do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.3/polisctl-v0.2.3-aarch64-apple-darwin.tar.gz"
      sha256 "4fa25674f057b1b3b92c046f272fe101a640c97ca068e2a1e92b7674a2fbee65"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.3/polisctl-v0.2.3-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "7c3b49ddd5dfccd302c34d1022c8900ad7acb9561383076ce58a861f7899b6c4"
    end

    on_intel do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.3/polisctl-v0.2.3-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "2b1fbd8338570b6d5f70330083a622077dadb314e992a54560d661f6a470a40b"
    end
  end

  def install
    bin.install "polisctl"
  end

  test do
    assert_match "polisctl", shell_output("#{bin}/polisctl --help")
  end
end
