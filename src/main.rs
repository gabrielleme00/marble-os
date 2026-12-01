#![no_std]
#![no_main]

#[macro_use]
extern crate marble_os;

use core::panic::PanicInfo;

static START_MSG: &str = "Kernel initialized successfully";
static PANIC_MSG: &str = "Kernel panic occurred";

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    marble_os::init();
    serial_println!("{}", START_MSG);
    println!("{}", START_MSG);
    loop {
        unsafe { core::arch::asm!("hlt"); }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    marble_os::serial::_print_panic(format_args!("{}: {info}\n", PANIC_MSG));
    marble_os::vga_buffer::_print_panic(format_args!("{}: {info}\n", PANIC_MSG));
    loop {
        unsafe { core::arch::asm!("hlt"); }
    }
}
