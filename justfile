target := "target/x86_64-marble/debug/marble-os"
iso    := "marble-os.iso"

default: run

build:
    cargo build

test:
    cargo test

iso: build
    cp {{target}} iso/boot/marble-os
    grub-mkrescue -o {{iso}} iso

run: iso
    qemu-system-x86_64 \
        -cdrom {{iso}} \
        -serial stdio \
        -monitor tcp:127.0.0.1:4444,server,nowait \
        -d int,cpu_reset \
        -no-reboot

clean:
    cargo clean
    rm -f {{iso}}