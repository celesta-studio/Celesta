# The Homebrew formula for the CLI alone. The release workflow's
# `Update Homebrew tap` job fills in the version and digests
# (scripts/update-homebrew-tap.py) and writes it to
# celesta-studio/homebrew-tap as Formula/celesta-cli.rb.
class CelestaCli < Formula
  desc "Command-line renderer for Celesta's code-first video compositions"
  homepage "https://celesta.natsuneko.cat/en/"
  version "@VERSION@"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-macos-arm64-cli.tar.gz"
      sha256 "@MACOS_SHA256@"
    end

    depends_on arch: :arm64
    # scripts/package-macos-cli.py fails a build whose programs need a later one.
    depends_on macos: :tahoe
  end

  on_linux do
    on_intel do
      url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-linux-x64.tar.gz"
      sha256 "@LINUX_SHA256@"
    end

    depends_on arch: :x86_64
  end

  # The FFmpeg plugin's libraries have @rpath IDs; without this, Homebrew
  # rewrites them and re-signs them ad hoc, and the plugin program, signed
  # with the Developer ID and the hardened runtime, refuses to load them.
  preserve_rpath

  def install
    # The programs find their runtime and plugins beside themselves, so the
    # folder stays whole and only the programs are linked.
    libexec.install Dir["*"]
    bin.install_symlink libexec/"bin/celesta", libexec/"bin/celesta-exporter"
  end

  def caveats
    on_linux do
      <<~EOS
        Rendering needs a Vulkan driver and libatomic from your distribution,
        for example on Ubuntu:
          sudo apt-get install libatomic1 libvulkan1 mesa-vulkan-drivers
      EOS
    end
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/celesta --version")
  end
end
