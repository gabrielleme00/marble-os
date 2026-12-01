#![no_std]
#![cfg_attr(test, no_main)]
#![feature(custom_test_frameworks, abi_x86_interrupt)]
#![test_runner(crate::testing::runner)]
#![reexport_test_harness_main = "test_main"]

pub mod gdt;
pub mod interrupts;
pub mod qemu;
pub mod serial;
pub mod testing;
pub mod vga_buffer;

#[cfg(test)]
crate::test_entry!();

/// Early hardware initialization shared by the kernel and every test binary.
pub fn init() {
    serial::init_ports();
    // The TSS (with the double-fault IST stack) must be loaded before the IDT can reference it.
    gdt::init_gdt();
    interrupts::init_idt();
}
