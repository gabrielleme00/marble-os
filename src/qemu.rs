use x86_64::instructions::port::Port;

/// I/O port of QEMU's `isa-debug-exit` device (see `scripts/runner.sh`).
const DEBUG_EXIT_PORT: u16 = 0xf4;

/// QEMU exits with status `(code << 1) | 1`, so these become 33 and 35.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum QemuExitCode {
    Success = 0x10,
    Failed = 0x11,
}

/// Terminates the QEMU VM through the `isa-debug-exit` device.
pub fn exit_qemu(code: QemuExitCode) -> ! {
    // SAFETY: the port belongs to the debug-exit device and has no memory effects.
    unsafe { Port::<u8>::new(DEBUG_EXIT_PORT).write(code as u8) };
    // Without the device (e.g. real hardware) the write is a no-op.
    loop {
        core::hint::spin_loop();
    }
}
