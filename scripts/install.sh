#!/bin/sh
set -eu

DEFAULT_BASE_URL="https://github.com/AthithianV/bullastrator/releases"
BASE_URL="${BULLASTRATOR_RELEASES_URL:-$DEFAULT_BASE_URL}"
VERSION="${BULLASTRATOR_VERSION:-latest}"
BIN_DIR="${BULLASTRATOR_INSTALL_DIR:-}"
NO_SUDO=0

usage() {
    cat <<'EOF'
Install Bullastrator CLI into your bin directory.

USAGE:
    install.sh [OPTIONS]

OPTIONS:
    --bin-dir <DIR>     Install directory (default: /usr/local/bin or ~/.local/bin)
    --version <TAG>     Release tag to install, e.g. v0.2.5 (default: latest)
    --base-url <URL>    Releases base URL (default: https://github.com/AthithianV/bullastrator/releases)
    --no-sudo           Never invoke sudo when writing to the install directory
    -h, --help          Show this help message
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --bin-dir)
            [ "$#" -ge 2 ] || { echo "error: --bin-dir requires a value" >&2; exit 1; }
            BIN_DIR="$2"
            shift 2
            ;;
        --bin-dir=*)
            BIN_DIR="${1#*=}"
            shift
            ;;
        --version)
            [ "$#" -ge 2 ] || { echo "error: --version requires a value" >&2; exit 1; }
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#*=}"
            shift
            ;;
        --base-url)
            [ "$#" -ge 2 ] || { echo "error: --base-url requires a value" >&2; exit 1; }
            BASE_URL="$2"
            shift 2
            ;;
        --base-url=*)
            BASE_URL="${1#*=}"
            shift
            ;;
        --no-sudo)
            NO_SUDO=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown option '$1'" >&2
            usage >&2
            exit 1
            ;;
    esac
done

BASE_URL="${BASE_URL%/}"

detect_target() {
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os" in
        Linux)
            case "$arch" in
                x86_64|amd64) echo "x86_64-unknown-linux-gnu" ;;
                aarch64|arm64) echo "aarch64-unknown-linux-gnu" ;;
                *)
                    echo "error: unsupported Linux architecture '$arch'" >&2
                    exit 1
                    ;;
            esac
            ;;
        Darwin)
            case "$arch" in
                arm64|aarch64) echo "aarch64-apple-darwin" ;;
                x86_64|amd64) echo "x86_64-apple-darwin" ;;
                *)
                    echo "error: unsupported macOS architecture '$arch'" >&2
                    exit 1
                    ;;
            esac
            ;;
        *)
            echo "error: unsupported OS '$os'" >&2
            exit 1
            ;;
    esac
}

download() {
    url="$1"
    dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$dest"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$dest" "$url"
    else
        echo "error: curl or wget is required to download bullastrator" >&2
        exit 1
    fi
}

sha256_file() {
    file="$1"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$file" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$file" | awk '{print $1}'
    else
        echo "error: sha256sum or shasum is required to verify the download" >&2
        exit 1
    fi
}

if [ -z "$BIN_DIR" ]; then
    if [ -w /usr/local/bin ] || { [ "$NO_SUDO" -eq 0 ] && command -v sudo >/dev/null 2>&1; }; then
        BIN_DIR="/usr/local/bin"
    else
        BIN_DIR="${HOME}/.local/bin"
    fi
fi

TARGET="$(detect_target)"
ARCHIVE="bullastrator-${TARGET}.tar.gz"
CHECKSUM="${ARCHIVE}.sha256"

if [ "$VERSION" = "latest" ]; then
    ARCHIVE_URL="${BASE_URL}/latest/download/${ARCHIVE}"
    CHECKSUM_URL="${BASE_URL}/latest/download/${CHECKSUM}"
else
    case "$VERSION" in
        v*|V*) TAG="$VERSION" ;;
        *) TAG="v${VERSION}" ;;
    esac
    ARCHIVE_URL="${BASE_URL}/download/${TAG}/${ARCHIVE}"
    CHECKSUM_URL="${BASE_URL}/download/${TAG}/${CHECKSUM}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

echo "Downloading bullastrator (${TARGET})..."
download "$ARCHIVE_URL" "$TMP_DIR/$ARCHIVE"
download "$CHECKSUM_URL" "$TMP_DIR/$CHECKSUM"

EXPECTED_SHA="$(awk '{print $1}' "$TMP_DIR/$CHECKSUM")"
ACTUAL_SHA="$(sha256_file "$TMP_DIR/$ARCHIVE")"
if [ -z "$EXPECTED_SHA" ] || [ "$EXPECTED_SHA" != "$ACTUAL_SHA" ]; then
    echo "error: SHA-256 verification failed (expected '$EXPECTED_SHA', got '$ACTUAL_SHA')" >&2
    exit 1
fi

tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"
if [ ! -f "$TMP_DIR/bullastrator" ]; then
    echo "error: archive did not contain 'bullastrator' binary" >&2
    exit 1
fi
chmod 755 "$TMP_DIR/bullastrator"

DEST_PATH="${BIN_DIR%/}/bullastrator"
if [ -w "$BIN_DIR" ] || { [ ! -e "$BIN_DIR" ] && [ -w "$(dirname "$BIN_DIR")" ]; }; then
    mkdir -p "$BIN_DIR"
    mv "$TMP_DIR/bullastrator" "$DEST_PATH"
elif [ "$NO_SUDO" -eq 0 ] && command -v sudo >/dev/null 2>&1; then
    echo "Installing to $DEST_PATH (requires sudo)..."
    sudo mkdir -p "$BIN_DIR"
    sudo mv "$TMP_DIR/bullastrator" "$DEST_PATH"
    sudo chmod 755 "$DEST_PATH"
else
    echo "error: cannot write to $BIN_DIR (re-run with sudo or --bin-dir \"\$HOME/.local/bin\")" >&2
    exit 1
fi

echo "Installed $("$DEST_PATH" --version) to $DEST_PATH"
case ":${PATH:-}:" in
    *":${BIN_DIR%/}:"*) ;;
    *)
        echo "Note: add ${BIN_DIR%/} to your PATH to run 'bullastrator' directly."
        ;;
esac
echo "Run 'bullastrator start' to configure and launch Bullastrator."
