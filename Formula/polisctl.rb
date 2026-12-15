# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0

class Polisctl < Formula
  desc "polisctl: identity, trust and credential operations for POLIS."
  homepage "https://github.com/a2aproject/polis"
  version "0.2.2"
  license "Apache-2.0"
  head "https://github.com/a2aproject/polis.git", branch: "main"

  on_macos do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.2/polisctl-v0.2.2-aarch64-apple-darwin.tar.gz"
      sha256 "22f19101c5556a8339aa3be1d663c2ede94f12f213c0f62253c67237019ee77d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.2/polisctl-v0.2.2-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "601fd807cc250501ecf732ae062edf3c02c54c73ced99fdf8115f33a702aaf81"
    end

    on_intel do
      url "https://github.com/a2aproject/polis/releases/download/agntcy-polis-cli-v0.2.2/polisctl-v0.2.2-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "3f2e954c93b6fd8923e80f21632d84acc7dc6a1973d9b2f1c3b2c25f147fdbc2"
    end
  end

  def install
    bin.install "polisctl"
  end

  test do
    assert_match "polisctl", shell_output("#{bin}/polisctl --help")
  end
end
