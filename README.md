# Marble OS

A small x86_64 hobby kernel written in Rust. It boots through GRUB (Multiboot2), switches to long mode in assembly, and prints to the VGA text buffer and the COM1 serial port.

## Requirements

- Rust nightly with the `rust-src` component (`rust-toolchain.toml` selects nightly; run `rustup component add rust-src` if the build complains)
- [`just`](https://github.com/casey/just)
- `nasm`
- `grub-mkrescue` (GRUB) and `xorriso`
- `qemu-system-x86_64`

## Usage

| Command      | What it does                                                    |
| ------------ | --------------------------------------------------------------- |
| `just run`   | Builds the kernel, creates `marble-os.iso` and boots it in QEMU |
| `just build` | Builds the kernel only                                          |
| `just iso`   | Builds the kernel and creates `marble-os.iso`                   |
| `just test`  | Runs the test suite (same as `cargo test`)                      |
| `just clean` | Removes build artifacts and the ISO                             |

`cargo run` also works: the cargo runner delegates to `just run`.

Serial output goes to the terminal (`-serial stdio`). The QEMU monitor listens on `127.0.0.1:4444`.

## Project layout

```
src/
  boot.asm        Multiboot2 header, page tables, stack guard page, long-mode switch, calls kernel_main
  main.rs         Kernel entry point (kernel_main) and panic handler
  lib.rs          Library crate shared by the kernel and the tests; init() sets up hardware
  gdt.rs          GDT and TSS, including the dedicated double-fault (IST) stack
  interrupts.rs   IDT with breakpoint and double-fault handlers
  vga_buffer.rs   VGA text-mode writer, print!/println!
  serial.rs       COM1 UART driver, serial_print!/serial_println!
  qemu.rs         Exits QEMU through the isa-debug-exit device
  testing.rs      Test framework: runner, panic handler, test_entry! macro
tests/            Integration tests, each one a separate bootable kernel
scripts/runner.sh Cargo runner (see Testing)
iso/              GRUB configuration used to build the ISO
build.rs          Assembles boot.asm with NASM and links it into every binary
linker.ld         Linker script (kernel loaded at 1 MiB)
x86_64-marble.json  Custom target specification (soft-float, no red zone)
```

## Testing

Tests run inside QEMU using Rust's `custom_test_frameworks`. Results are reported over serial, and the VM exits through QEMU's `isa-debug-exit` device so `cargo test` gets a normal pass/fail status.

```
cargo test                       # everything
cargo test --lib                 # unit tests inside src/
cargo test --test basic_boot     # a single integration test
TEST_TIMEOUT=60 cargo test       # change the per-binary timeout (default 30s)
```

`scripts/runner.sh` is the cargo runner. For a test binary it builds a temporary GRUB ISO and runs QEMU headless. For the kernel binary itself it calls `just run`.

### Writing tests

**Unit tests** live next to the code. Add `#[test_case]` functions in a `#[cfg(test)] mod tests`, as in `vga_buffer.rs` and `serial.rs`.

**Integration tests** are files in `tests/`. Each one is its own kernel. Start from `tests/basic_boot.rs`:

```rust
#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(marble_os::testing::runner)]
#![reexport_test_harness_main = "test_main"]

marble_os::test_entry!();

#[test_case]
fn my_test() {
    assert_eq!(1 + 1, 2);
}
```

`test_entry!()` generates `kernel_main` and the panic handler. The crate attributes must stay in each test file.

Tests that expect a panic or a fault can't use the harness, because success is the panic itself. These are registered with `harness = false` in `Cargo.toml` and define their own `kernel_main` and panic handler:

- `tests/should_panic.rs`: a panic reaches the panic handler.
- `tests/stack_overflow.rs`: a kernel stack overflow hits the guard page and ends in the real double-fault handler on its IST stack.

## Notes

- The kernel is built with `-sse,+soft-float`, so floating point is done in software and no FPU/SSE setup is needed at boot.
- Only the first 1 GiB is identity-mapped. The first 2 MiB use 4 KiB pages and the rest use 2 MiB pages.
- The boot stack is 64 KiB with an unmapped guard page below it, so an overflow raises a page fault instead of corrupting the page tables. The page fault escalates to a double fault, which runs on its own IST stack (`gdt.rs`).
- `init()` must load the GDT/TSS before the IDT, because the double-fault IDT entry refers to the IST stack in the TSS.
- The Multiboot2 magic and info pointer are not passed to `kernel_main` yet.
