use core::{fmt, ptr::NonNull};
use volatile::VolatilePtr;

const BUFFER_HEIGHT: usize = 25;
const BUFFER_WIDTH: usize = 80;
const LAST_ROW: usize = BUFFER_HEIGHT - 1;
const VGA_BUFFER_ADDRESS: usize = 0xb8000;

/// Prints formatted text to the VGA text buffer without a newline.
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga_buffer::_print(format_args!($($arg)*)));
}

/// Prints formatted text to the VGA text buffer with a newline at the end.
#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    // Interrupts are masked while the lock is held, so an interrupt handler that prints
    // can't deadlock against the code it interrupted.
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().write_fmt(args).unwrap();
    });
}

/// Like [`_print`], but never deadlocks. Meant for the panic handler, where the lock may be
/// held by the code that panicked.
#[doc(hidden)]
pub fn _print_panic(args: fmt::Arguments) {
    use core::fmt::Write;
    if WRITER.is_locked() {
        // SAFETY: nothing runs after a panic, so the previous holder never resumes. The
        // worst case is a half-written cell on screen.
        unsafe { WRITER.force_unlock() };
    }
    let _ = WRITER.lock().write_fmt(args);
}

/// Global static instance of the VGA text buffer writer.
pub static WRITER: spin::Mutex<Writer> =
    spin::Mutex::new(Writer::new(ColorCode::new(Color::Yellow, Color::Black)));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ColorCode(u8);

impl ColorCode {
    pub const fn new(foreground: Color, background: Color) -> ColorCode {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

/// Writes text to the bottom row of the VGA text buffer, scrolling the screen up as needed.
pub struct Writer {
    column_position: usize,
    /// Set by `\n`; the scroll is deferred until the next character so no blank row trails the output.
    pending_newline: bool,
    color_code: ColorCode,
}

impl Writer {
    pub const fn new(color_code: ColorCode) -> Self {
        Self {
            column_position: 0,
            pending_newline: false,
            color_code,
        }
    }

    /// Returns a volatile pointer to the [row][col] cell of the VGA buffer.
    #[inline]
    fn char_ptr(&mut self, row: usize, col: usize) -> VolatilePtr<'_, ScreenChar> {
        assert!(row < BUFFER_HEIGHT && col < BUFFER_WIDTH);
        // SAFETY: the index is in bounds (asserted above) and the VGA text buffer
        // is identity-mapped at this address; `&mut self` guarantees exclusive access.
        unsafe {
            let cell = (VGA_BUFFER_ADDRESS as *mut ScreenChar).add(row * BUFFER_WIDTH + col);
            VolatilePtr::new(NonNull::new_unchecked(cell))
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => {
                // A second consecutive newline is a blank line, so the first must scroll now.
                if self.pending_newline {
                    self.new_line();
                }
                self.pending_newline = true;
            }
            byte => {
                if self.pending_newline {
                    self.new_line();
                    self.pending_newline = false;
                }
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                }

                let col = self.column_position;
                let screen_char = ScreenChar {
                    ascii_character: byte,
                    color_code: self.color_code,
                };
                self.char_ptr(LAST_ROW, col).write(screen_char);
                self.column_position += 1;
            }
        }
    }

    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x20..=0x7e | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xfe),
            }
        }
    }

    fn new_line(&mut self) {
        for row in 1..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let character = self.char_ptr(row, col).read();
                self.char_ptr(row - 1, col).write(character);
            }
        }
        self.clear_row(LAST_ROW);
        self.column_position = 0;
    }

    fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        for col in 0..BUFFER_WIDTH {
            self.char_ptr(row, col).write(blank);
        }
    }
}

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer over a freshly cleared screen, so tests don't depend on earlier output.
    fn fresh_writer() -> Writer {
        let mut writer = Writer::new(ColorCode::new(Color::Yellow, Color::Black));
        for row in 0..BUFFER_HEIGHT {
            writer.clear_row(row);
        }
        writer
    }

    fn char_at(writer: &mut Writer, row: usize, col: usize) -> u8 {
        writer.char_ptr(row, col).read().ascii_character
    }

    #[test_case]
    fn color_code_packs_foreground_and_background() {
        assert_eq!(ColorCode::new(Color::Yellow, Color::Black).0, 0x0e);
        assert_eq!(ColorCode::new(Color::White, Color::Blue).0, 0x1f);
    }

    #[test_case]
    fn write_byte_uses_last_row_and_color() {
        let mut writer = fresh_writer();
        writer.write_byte(b'A');

        let cell = writer.char_ptr(LAST_ROW, 0).read();
        assert_eq!(cell.ascii_character, b'A');
        assert_eq!(cell.color_code, ColorCode::new(Color::Yellow, Color::Black));
    }

    #[test_case]
    fn newline_scrolls_only_when_next_char_arrives() {
        let mut writer = fresh_writer();
        writer.write_string("a\n");
        assert_eq!(char_at(&mut writer, LAST_ROW, 0), b'a');

        writer.write_string("b");
        assert_eq!(char_at(&mut writer, LAST_ROW - 1, 0), b'a');
        assert_eq!(char_at(&mut writer, LAST_ROW, 0), b'b');
    }

    #[test_case]
    fn consecutive_newlines_leave_a_blank_row() {
        let mut writer = fresh_writer();
        writer.write_string("a\n\nb");

        assert_eq!(char_at(&mut writer, LAST_ROW - 2, 0), b'a');
        assert_eq!(char_at(&mut writer, LAST_ROW - 1, 0), b' ');
        assert_eq!(char_at(&mut writer, LAST_ROW, 0), b'b');
    }

    #[test_case]
    fn long_line_wraps_at_buffer_width() {
        let mut writer = fresh_writer();
        for _ in 0..BUFFER_WIDTH {
            writer.write_byte(b'x');
        }
        assert_eq!(char_at(&mut writer, LAST_ROW, BUFFER_WIDTH - 1), b'x');

        writer.write_byte(b'y');
        assert_eq!(char_at(&mut writer, LAST_ROW - 1, BUFFER_WIDTH - 1), b'x');
        assert_eq!(char_at(&mut writer, LAST_ROW, 0), b'y');
    }

    #[test_case]
    fn non_printable_bytes_are_replaced() {
        let mut writer = fresh_writer();
        // "é" is two UTF-8 bytes, each replaced by 0xfe.
        writer.write_string("é");

        assert_eq!(char_at(&mut writer, LAST_ROW, 0), 0xfe);
        assert_eq!(char_at(&mut writer, LAST_ROW, 1), 0xfe);
    }

    #[test_case]
    fn writing_many_lines_does_not_panic() {
        use core::fmt::Write;

        let mut writer = fresh_writer();
        for i in 0..(BUFFER_HEIGHT * 4) {
            writeln!(writer, "line {i}").unwrap();
        }
        // The last line written is still visible on the bottom row.
        writer.write_byte(b'.');
        assert_eq!(char_at(&mut writer, LAST_ROW - 1, 0), b'l');
    }
}
