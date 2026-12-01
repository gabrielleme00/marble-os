//! Template for integration tests: each file in `tests/` is its own bootable kernel.
//! Copy this file and add `#[test_case]` functions.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(marble_os::testing::runner)]
#![reexport_test_harness_main = "test_main"]

use marble_os::println;

marble_os::test_entry!();

#[test_case]
fn println_works() {
    println!("test_println output");
}
