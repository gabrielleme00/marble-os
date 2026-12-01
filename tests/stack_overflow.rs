//! Checks that a kernel stack overflow hits the guard page and ends in the kernel's real
//! double-fault handler, running on its dedicated IST stack. Runs without the test harness
//! because success is the handler's panic, not a returning test.

#![no_std]
#![no_main]

use core::{fmt, fmt::Write, panic::PanicInfo};
use marble_os::{
    qemu::{QemuExitCode, exit_qemu},
    serial_print, serial_println,
};

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    marble_os::init();

    serial_print!("stack_overflow::stack_overflow...\t");
    stack_overflow();

    serial_println!("[test did not overflow the stack]");
    exit_qemu(QemuExitCode::Failed);
}

#[allow(unconditional_recursion)]
fn stack_overflow() {
    stack_overflow();
    // Prevents the compiler from turning the recursion into a loop.
    core::hint::black_box(());
}

/// Fixed-size buffer so the panic message can be inspected without an allocator.
/// Output past the capacity is dropped; the part we look for comes first.
struct MessageBuf {
    data: [u8; 128],
    len: usize,
}

impl fmt::Write for MessageBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let n = s.len().min(self.data.len() - self.len);
        self.data[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let mut buf = MessageBuf { data: [0; 128], len: 0 };
    let _ = write!(buf, "{}", info.message());

    let from_double_fault = core::str::from_utf8(&buf.data[..buf.len])
        .is_ok_and(|msg| msg.contains("DOUBLE FAULT"));
    if from_double_fault {
        serial_println!("[ok]");
        exit_qemu(QemuExitCode::Success);
    }
    marble_os::testing::panic_handler(info)
}
