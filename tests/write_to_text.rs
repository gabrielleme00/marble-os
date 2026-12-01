//! Checks that kernel code is mapped read-only: writing to it raises a page fault. Runs without the test harness because success is the page-fault handler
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


#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    serial::init_ports();
    TEST_IDT.load();

    serial_print!("write_to_text::write_to_text...\t");
    // SAFETY: deliberately invalid write; it must fault instead of patching the code.
    unsafe { (kernel_main as usize as *mut u8).write_volatile(0) };

    serial_println!("[test did not fault]");
    exit_qemu(QemuExitCode::Failed);
}

extern "x86-interrupt" fn page_fault_handler(
    _stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    let expected = PageFaultErrorCode::PROTECTION_VIOLATION | PageFaultErrorCode::CAUSED_BY_WRITE;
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
