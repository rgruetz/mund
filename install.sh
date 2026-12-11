#!/bin/sh
# Installs the mund binary from GitHub releases (macOS and Linux).
#
#   curl --proto '=https' --tlsv1.2 -fsSL https://github.com/rgruetz/mund/releases/latest/download/install.sh | sh
#
# What it does: works out which build fits this machine, downloads it from the
# GitHub release, verifies its SHA-256 checksum, and copies the single `mund`
# binary into ~/.local/bin. It never uses sudo and never edits shell profiles.
#
# Settings (environment variables):
#   MUND_VERSION      release tag to install, e.g. v0.2.0 (default: latest)
#   MUND_INSTALL_DIR  where to put the binary (default: ~/.local/bin)
#   MUND_BASE_URL     download from here instead of GitHub (mirrors, testing)

set -eu

REPO="rgruetz/mund"

say() {
    printf 'mund: %s\n' "$*"
}

fail() {
    say "error: $*" >&2
    exit 1
}

# Defines `download` and `sha256` using whichever tools this system has.
pick_tools() {
    for tool in uname tar mktemp cut; do
        command -v "$tool" >/dev/null 2>&1 || fail "needs '$tool'"
    done

    # Insist on HTTPS for GitHub downloads; a custom mirror may be anything.
    if [ -n "${MUND_BASE_URL:-}" ]; then
        curl_secure=""
    else
        curl_secure="--proto =https --tlsv1.2"
    fi

    if command -v curl >/dev/null 2>&1; then
        # shellcheck disable=SC2086 # $curl_secure is deliberately split into flags.
        download() { curl $curl_secure -fsSL "$1" -o "$2"; }
    elif command -v wget >/dev/null 2>&1; then
        download() { wget -qO "$2" "$1"; }
    else
        fail "needs curl or wget"
    fi

    if command -v sha256sum >/dev/null 2>&1; then
        sha256() { sha256sum "$1" | cut -d' ' -f1; }
    elif command -v shasum >/dev/null 2>&1; then
        sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
    else
        fail "needs sha256sum or shasum to verify the download"
    fi
}

# Sets `target` to the release build for this OS and CPU.
pick_target() {
    os=$(uname -s)
    arch=$(uname -m)

    case "$os" in
        Linux) os_part="unknown-linux-musl" ;;
        Darwin) os_part="apple-darwin" ;;
        *) fail "unsupported system: $os (mund supports macOS and Linux)" ;;
    esac

    case "$arch" in
        x86_64 | amd64) arch_part="x86_64" ;;
        arm64 | aarch64) arch_part="aarch64" ;;
        *) fail "unsupported CPU: $arch" ;;
    esac

    # A shell running under Rosetta reports x86_64 on Apple Silicon; prefer native.
    if [ "$os" = "Darwin" ] && [ "$arch_part" = "x86_64" ] &&
        [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = "1" ]; then
        arch_part="aarch64"
    fi

    target="${arch_part}-${os_part}"
}

main() {
    version="${MUND_VERSION:-latest}"
    install_dir="${MUND_INSTALL_DIR:-$HOME/.local/bin}"

    pick_tools
    pick_target
    asset="mund-${target}.tar.gz"

    if [ -n "${MUND_BASE_URL:-}" ]; then
        base="$MUND_BASE_URL"
    elif [ "$version" = "latest" ]; then
        base="https://github.com/$REPO/releases/latest/download"
    else
        base="https://github.com/$REPO/releases/download/$version"
    fi

    # Download and verify ------------------------------------------------------

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT

    say "downloading $asset ($version)"
    download "$base/$asset" "$tmp/$asset" || fail "couldn't download $base/$asset"
    download "$base/$asset.sha256" "$tmp/$asset.sha256" || fail "couldn't download the checksum"

    expected=$(cut -d' ' -f1 <"$tmp/$asset.sha256")
    actual=$(sha256 "$tmp/$asset")
    [ "$expected" = "$actual" ] || fail "checksum mismatch for $asset; not installing"

    # Install -------------------------------------------------------------------

    tar -xzf "$tmp/$asset" -C "$tmp"
    mkdir -p "$install_dir"

    # Copy then rename, so a mund that's already running is never half-overwritten.
    cp "$tmp/mund-$target/mund" "$install_dir/.mund.tmp"
    chmod 755 "$install_dir/.mund.tmp"
    mv "$install_dir/.mund.tmp" "$install_dir/mund"

    say "installed $("$install_dir/mund" --version) to $install_dir/mund"

    case ":$PATH:" in
        *":$install_dir:"*) ;;
        *)
            say "$install_dir isn't on your PATH. Add this to your shell profile:"
            say "  export PATH=\"$install_dir:\$PATH\""
            ;;
    esac

    # Upgrades refresh the agent skill; first installs point at setup.
    if [ -f "${MUND_CONFIG:-${XDG_CONFIG_HOME:-$HOME/.config}/mund/config.yaml}" ]; then
        "$install_dir/mund" skills install || say "couldn't refresh the agent skill; run 'mund skills install'"
    else
        say "next: run 'mund init --root <folder>' to keep your data in <folder>/mund (a synced folder such as OneDrive works well)"
    fi
}

# Everything above only defines functions. Nothing runs until this last line,
# so if a download is cut off halfway through `curl | sh`, nothing runs at all.
main "$@"
