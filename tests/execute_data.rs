//! Checks that data is mapped no-execute: jumping into it raises a page fault. Runs without the test harness because success is the page-fault handler
//! being reached with the expected error code.

#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use core::panic::PanicInfo;
use marble_os::{
    qemu::{QemuExitCode, exit_qemu},
    serial, serial_print, serial_println,
};
use spin::lazylock::LazyLock;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};

static TEST_IDT: LazyLock<InterruptDescriptorTable> = LazyLock::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.page_fault.set_handler_fn(page_fault_handler);
    idt
});

/// A `ret` instruction living in a data page.
static CODE: u8 = 0xc3;

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    serial::init_ports();
    TEST_IDT.load();

    serial_print!("execute_data::execute_data...\t");
    // SAFETY: deliberately invalid jump; it must fault instead of executing data.
    unsafe {
        let code: extern "C" fn() = core::mem::transmute(&raw const CODE);
        code();
    }

    serial_println!("[test did not fault]");
    exit_qemu(QemuExitCode::Failed);
}

extern "x86-interrupt" fn page_fault_handler(
    _stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    let expected = PageFaultErrorCode::PROTECTION_VIOLATION | PageFaultErrorCode::INSTRUCTION_FETCH;
    if error_code.contains(expected) {
        serial_println!("[ok]");
        exit_qemu(QemuExitCode::Success);
    }
    serial_println!("[failed]\n\nunexpected page fault error code: {error_code:?}");
    exit_qemu(QemuExitCode::Failed);
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    marble_os::testing::panic_handler(info)
}
