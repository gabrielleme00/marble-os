//! Checks that a panic reaches the panic handler. Runs without the test harness
//! because success is the panic itself, not a returning test.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use marble_os::{
    qemu::{QemuExitCode, exit_qemu},
    serial_print, serial_println,
};

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    marble_os::init();
    serial_print!("should_panic::should_panic...\t");
    assert_eq!(0, 1);
    serial_println!("[test did not panic]");
    exit_qemu(QemuExitCode::Failed);
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    serial_println!("[ok]");
    exit_qemu(QemuExitCode::Success);
}
