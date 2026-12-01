#!/usr/bin/env bash
# Cargo runner. `cargo run` (the kernel binary itself) delegates to `just run`;
# test kernels are wrapped in a GRUB ISO and run headless in QEMU, mapping the
# isa-debug-exit status (33 = success) to a normal 0/1 exit code.
set -euo pipefail

kernel="$1"
root="$(cd "$(dirname "$0")/.." && pwd)"

if [[ "$(basename "$kernel")" == "marble-os" ]]; then
    cd "$root"
    exec just run
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cp -r "$root/iso" "$tmp/iso"
cp "$kernel" "$tmp/iso/boot/marble-os"
grub-mkrescue -o "$tmp/test.iso" "$tmp/iso" >/dev/null 2>&1

set +e
# stdin from /dev/null: `timeout` runs QEMU in a background process group, and QEMU's
# `-serial stdio` then gets stopped (SIGTTOU/SIGTTIN) when it touches an interactive terminal.
timeout "${TEST_TIMEOUT:-30}" qemu-system-x86_64 \
    -cdrom "$tmp/test.iso" \
    -serial stdio \
    -display none \
    -no-reboot \
    -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
    </dev/null
status=$?
set -e

case $status in
    33) exit 0 ;;
    124) echo "test timed out after ${TEST_TIMEOUT:-30}s" >&2; exit 1 ;;
    *) exit 1 ;;
esac
