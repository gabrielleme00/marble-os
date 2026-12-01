#![no_std]
#![no_main]

#[macro_use]
extern crate marble_os;

use core::panic::PanicInfo;

static START_MSG: &str = "Kernel initialized successfully";
static PANIC_MSG: &str = "Kernel panic occurred";
const MULTIBOOT2_MAGIC: u32 = 0x36d7_6289;

/// Entered from `boot.asm` with the values the Multiboot2 loader left in EAX and EBX.
#[unsafe(no_mangle)]
pub extern "C" fn kernel_main(multiboot_magic: u32, multiboot_info_addr: usize) -> ! {
    marble_os::init();
    assert_eq!(multiboot_magic, MULTIBOOT2_MAGIC, "not booted by a Multiboot2 loader");
    serial_println!("{}", START_MSG);
    println!("{}", START_MSG);
    serial_println!("multiboot2 info at {:#x}", multiboot_info_addr);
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
