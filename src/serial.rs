use core::fmt;

use x86_64::instructions::port::Port;

const COM1: u16 = 0x3F8;

// Register offsets from the UART base port.
const DATA: u16 = 0; // data / divisor latch low (DLAB=1)
const INT_ENABLE: u16 = 1; // interrupt enable / divisor latch high (DLAB=1)
const FIFO_CTRL: u16 = 2;
const LINE_CTRL: u16 = 3;
const MODEM_CTRL: u16 = 4;
const LINE_STATUS: u16 = 5;

const LSR_TX_EMPTY: u8 = 0x20;

/// Global COM1 serial port.
pub static SERIAL1: spin::Mutex<SerialPort> = spin::Mutex::new(SerialPort::new(COM1));

/// Initializes COM1. Call once during early boot, before any serial output.
pub fn init_ports() {
    SERIAL1.lock().init();
}

/// Prints formatted text to the serial port without a newline.
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => ($crate::serial::_print(format_args!($($arg)*)));
}

/// Prints formatted text to the serial port with a newline at the end.
#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => ($crate::serial_print!("{}\n", format_args!($($arg)*)));
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    // Interrupts are masked while the lock is held, so an interrupt handler that prints
    // can't deadlock against the code it interrupted.
    x86_64::instructions::interrupts::without_interrupts(|| {
        SERIAL1.lock().write_fmt(args).unwrap();
    });
}

/// Like [`_print`], but never blocks on the lock. Meant for the panic handler,
/// where the lock may be held by the code that panicked.
#[doc(hidden)]
pub fn _print_panic(args: fmt::Arguments) {
    use core::fmt::Write;
    match SERIAL1.try_lock() {
        Some(mut port) => {
            let _ = port.write_fmt(args);
        }
        // Already initialized at boot; a fresh handle only needs the port address.
        None => {
            let _ = SerialPort::new(COM1).write_fmt(args);
        }
    }
}

pub struct SerialPort {
    data: Port<u8>,
    int_enable: Port<u8>,
    fifo_ctrl: Port<u8>,
    line_ctrl: Port<u8>,
    modem_ctrl: Port<u8>,
    line_status: Port<u8>,
}

impl SerialPort {
    pub const fn new(base: u16) -> Self {
        Self {
            data: Port::new(base + DATA),
            int_enable: Port::new(base + INT_ENABLE),
            fifo_ctrl: Port::new(base + FIFO_CTRL),
            line_ctrl: Port::new(base + LINE_CTRL),
            modem_ctrl: Port::new(base + MODEM_CTRL),
            line_status: Port::new(base + LINE_STATUS),
        }
    }

    /// Configures the UART: 38400 baud, 8 data bits, no parity, one stop bit, FIFO on.
    pub fn init(&mut self) {
        // SAFETY: these are the UART's own registers; configuring them has no memory effects.
        unsafe {
            self.int_enable.write(0x00); // disable UART interrupts
            self.line_ctrl.write(0x80); // set DLAB to program the baud divisor
            self.data.write(0x03); // divisor = 3 (low byte)
            self.int_enable.write(0x00); // divisor = 3 (high byte)
            self.line_ctrl.write(0x03); // 8N1, clear DLAB
            self.fifo_ctrl.write(0xC7); // enable and clear FIFOs, 14-byte threshold
            self.modem_ctrl.write(0x0B); // DTR, RTS, OUT2
        }
    }

    /// Writes a single raw byte, waiting until the transmitter is ready.
    pub fn send(&mut self, byte: u8) {
        // SAFETY: these are the UART's own registers; no memory effects.
        unsafe {
            while self.line_status.read() & LSR_TX_EMPTY == 0 {
                core::hint::spin_loop();
            }
            self.data.write(byte);
        }
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.send(b'\r');
            }
            self.send(byte);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    const MCR_LOOPBACK: u8 = 0x1E;
    const MCR_NORMAL: u8 = 0x0B;
    const LSR_DATA_READY: u8 = 0x01;

    /// Routes transmitted bytes back to the receiver so output can be inspected.
    fn enter_loopback(port: &mut SerialPort) {
        port.init();
        // SAFETY: UART register write, no memory effects.
        unsafe { port.modem_ctrl.write(MCR_LOOPBACK) };
    }

    fn leave_loopback(port: &mut SerialPort) {
        // SAFETY: UART register write, no memory effects.
        unsafe { port.modem_ctrl.write(MCR_NORMAL) };
    }

    fn receive(port: &mut SerialPort) -> u8 {
        // SAFETY: UART register reads, no memory effects.
        unsafe {
            for _ in 0..1_000_000 {
                if port.line_status.read() & LSR_DATA_READY != 0 {
                    return port.data.read();
                }
            }
        }
        panic!("no byte received in loopback mode");
    }

    #[test_case]
    fn sent_byte_is_received_in_loopback() {
        let mut port = SerialPort::new(COM1);
        enter_loopback(&mut port);
        port.send(0xAE);
        let received = receive(&mut port);
        leave_loopback(&mut port);

        assert_eq!(received, 0xAE);
    }

    #[test_case]
    fn newline_is_sent_as_crlf() {
        let mut port = SerialPort::new(COM1);
        enter_loopback(&mut port);
        port.write_str("a\n").unwrap();
        let received = [receive(&mut port), receive(&mut port), receive(&mut port)];
        leave_loopback(&mut port);

        assert_eq!(received, [b'a', b'\r', b'\n']);
    }

    #[test_case]
    fn serial_println_does_not_panic() {
        serial_println!("serial test output {}", 42);
    }
}
