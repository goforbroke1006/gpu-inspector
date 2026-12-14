#!/usr/bin/env bash
# Prepare a Linux machine for building gpu-inspector (linux-amd64 + windows-64).
set -euo pipefail

LINUX_TARGET=x86_64-unknown-linux-gnu
WINDOWS_TARGET=x86_64-pc-windows-gnu
WINDOWS_LINKER=x86_64-w64-mingw32-gcc

cd "$(dirname "$0")"

if ! command -v rustup >/dev/null; then
    echo "error: rustup not found. Install it from https://rustup.rs" >&2
    exit 1
fi

rustup target add "$LINUX_TARGET" "$WINDOWS_TARGET"

if ! command -v "$WINDOWS_LINKER" >/dev/null; then
    if command -v apt-get >/dev/null; then
        sudo apt-get update && sudo apt-get install -y mingw-w64
    elif command -v dnf >/dev/null; then
        sudo dnf install -y mingw64-gcc
    elif command -v pacman >/dev/null; then
        sudo pacman -S --needed --noconfirm mingw-w64-gcc
    else
        echo "error: install mingw-w64 ($WINDOWS_LINKER) manually" >&2
        exit 1
    fi
fi

cargo generate-lockfile
cargo fetch --locked

echo "Setup complete."
