//! Custom test framework: tests run inside QEMU and report over serial.

use core::panic::PanicInfo;

use crate::{
    qemu::{QemuExitCode, exit_qemu},
    serial, serial_print, serial_println,
};

/// Generates the entry point and panic handler of a test kernel.
///
/// The crate root must also declare:
/// ```rust
/// #![no_main]
/// #![feature(custom_test_frameworks)]
/// #![test_runner(marble_os::testing::runner)]
/// #![reexport_test_harness_main = "test_main"]
/// ```
#[macro_export]
macro_rules! test_entry {
    () => {
        #[unsafe(no_mangle)]
        pub extern "C" fn kernel_main() -> ! {
            $crate::init();
            test_main();
            loop {
                unsafe { core::arch::asm!("hlt"); }
            }
        }

        #[panic_handler]
        fn panic(info: &core::panic::PanicInfo) -> ! {
            $crate::testing::panic_handler(info)
        }
    };
}

/// Anything runnable as a `#[test_case]`; prints its name and result.
pub trait Testable {
    fn run(&self);
}

impl<T: Fn()> Testable for T {
    fn run(&self) {
        serial_print!("{}...\t", core::any::type_name::<T>());
        self();
        serial_println!("[ok]");
    }
}

/// Test runner for `#![test_runner(...)]`. Exits QEMU with success once all tests pass.
pub fn runner(tests: &[&dyn Testable]) {
    serial_println!("Running {} tests", tests.len());
    for test in tests {
        test.run();
    }
    exit_qemu(QemuExitCode::Success);
}

/// Panic handler for test binaries. Reports the failure and exits QEMU with failure.
pub fn panic_handler(info: &PanicInfo) -> ! {
    serial::_print_panic(format_args!("[failed]\n\nError: {info}\n"));
    exit_qemu(QemuExitCode::Failed);
}
