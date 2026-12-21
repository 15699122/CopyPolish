//! Windows Console 输入适配器（零新增依赖）。
//!
//! `crossterm 0.29.0` 在 Windows 上存在两处限制：
//! 1. `parse_key_event_record` 未检查 `key_down`，导致 UTF-16 代理对的 key-up 事件
//!    破坏 `surrogate_buffer`，所有非 BMP emoji（如 `🙂`、`🚀`）被静默丢弃；
//! 2. Windows 侧不产生 `Event::Paste`，Windows Terminal 默认将右键 / `Ctrl+V` /
//!    `Ctrl+Shift+V` 展开为 `KEY_EVENT_RECORD` 序列。
//!
//! 本模块提供：
//! - 跨平台纯函数层（`SurrogateDecoder`、`decode_win_key_batch`），在 Linux/Windows 均运行单测；
//! - Windows 专用 `ReadConsoleInputW` FFI 层（4 个 `kernel32` 函数），忽略代理 key-up、
//!   成对解码高低代理，并将同批连续可打印字符与换行聚合为单条 `Event::Paste`。

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

const RIGHT_ALT_PRESSED: u32 = 0x0001;
const LEFT_ALT_PRESSED: u32 = 0x0002;
const RIGHT_CTRL_PRESSED: u32 = 0x0004;
const LEFT_CTRL_PRESSED: u32 = 0x0008;
const SHIFT_PRESSED: u32 = 0x0010;

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_CAPITAL: u16 = 0x14;
const VK_ESCAPE: u16 = 0x1B;
const VK_PRIOR: u16 = 0x21;
const VK_NEXT: u16 = 0x22;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_INSERT: u16 = 0x2D;
const VK_DELETE: u16 = 0x2E;
const VK_F1: u16 = 0x70;
const VK_F24: u16 = 0x87;
const VK_NUMLOCK: u16 = 0x90;
const VK_SCROLL: u16 = 0x91;
const VK_OEM_2: u16 = 0xBF;

/// 从 Win32 `KEY_EVENT_RECORD` 提取的平台无关输入记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawWinKeyRecord {
    pub key_down: bool,
    pub repeat_count: u16,
    pub virtual_key_code: u16,
    pub u_char: u16,
    pub control_key_state: u32,
}

/// 跨记录保存 UTF-16 高代理单元，并忽略代理 key-up 事件。
#[derive(Clone, Copy, Debug, Default)]
pub struct SurrogateDecoder {
    high: Option<u16>,
}

impl SurrogateDecoder {
    pub const fn new() -> Self {
        Self { high: None }
    }

    pub fn feed(&mut self, key_down: bool, u_char: u16) -> Option<char> {
        let is_high = (0xD800..=0xDBFF).contains(&u_char);
        let is_low = (0xDC00..=0xDFFF).contains(&u_char);

        if !key_down {
            // 关键修复：忽略代理 key-up，避免破坏刚暂存的高代理。
            return None;
        }

        if is_high {
            self.high = Some(u_char);
            return None;
        }

        if is_low {
            let high = self.high.take()?;
            return char::decode_utf16([high, u_char])
                .next()
                .and_then(Result::ok);
        }

        if u_char != 0 {
            self.high = None;
            return char::from_u32(u32::from(u_char));
        }

        None
    }

    pub fn clear(&mut self) {
        self.high = None;
    }
}

fn modifiers_from_state(state: u32) -> KeyModifiers {
    let mut mods = KeyModifiers::NONE;
    if (state & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED)) != 0 {
        mods |= KeyModifiers::CONTROL;
    }
    if (state & (LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED)) != 0 {
        mods |= KeyModifiers::ALT;
    }
    if (state & SHIFT_PRESSED) != 0 {
        mods |= KeyModifiers::SHIFT;
    }
    mods
}

fn is_alt_gr(state: u32, u_char: u16) -> bool {
    u_char != 0 && (state & LEFT_CTRL_PRESSED) != 0 && (state & RIGHT_ALT_PRESSED) != 0
}

fn is_modifier_vk(vk: u16) -> bool {
    matches!(
        vk,
        VK_SHIFT | VK_CONTROL | VK_MENU | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL
    )
}

fn flush_paste(buf: &mut String, count: &mut usize, out: &mut Vec<Event>) {
    if *count == 0 {
        return;
    }
    if *count == 1 {
        let ch = buf.chars().next().unwrap_or('\0');
        let code = if ch == '\r' || ch == '\n' {
            KeyCode::Enter
        } else {
            KeyCode::Char(ch)
        };
        out.push(Event::Key(KeyEvent::new_with_kind(
            code,
            KeyModifiers::NONE,
            KeyEventKind::Press,
        )));
    } else {
        out.push(Event::Paste(std::mem::take(buf)));
    }
    buf.clear();
    *count = 0;
}

fn map_non_printable_key(record: RawWinKeyRecord) -> Option<KeyEvent> {
    let mods = modifiers_from_state(record.control_key_state);
    let vk = record.virtual_key_code;
    let code = match vk {
        VK_BACK => KeyCode::Backspace,
        VK_TAB => {
            if mods.contains(KeyModifiers::SHIFT) {
                return Some(KeyEvent::new_with_kind(
                    KeyCode::BackTab,
                    mods,
                    KeyEventKind::Press,
                ));
            }
            KeyCode::Tab
        }
        VK_RETURN => KeyCode::Enter,
        VK_ESCAPE => KeyCode::Esc,
        VK_PRIOR => KeyCode::PageUp,
        VK_NEXT => KeyCode::PageDown,
        VK_END => KeyCode::End,
        VK_HOME => KeyCode::Home,
        VK_LEFT => KeyCode::Left,
        VK_UP => KeyCode::Up,
        VK_RIGHT => KeyCode::Right,
        VK_DOWN => KeyCode::Down,
        VK_INSERT => KeyCode::Insert,
        VK_DELETE => KeyCode::Delete,
        VK_F1..=VK_F24 => KeyCode::F((vk - VK_F1 + 1) as u8),
        VK_OEM_2 if mods.contains(KeyModifiers::CONTROL) => {
            let ch = if mods.contains(KeyModifiers::SHIFT) {
                '?'
            } else {
                '/'
            };
            KeyCode::Char(ch)
        }
        _ => {
            let u = record.u_char;
            if mods.contains(KeyModifiers::CONTROL) {
                match u {
                    0x01..=0x1A => KeyCode::Char((b'a' + (u as u8 - 1)) as char),
                    0x1F => KeyCode::Char('\x1f'),
                    0x3F => KeyCode::Char('?'),
                    0x2F => KeyCode::Char('/'),
                    _ => return None,
                }
            } else if u != 0 {
                KeyCode::Char(char::from_u32(u32::from(u))?)
            } else {
                return None;
            }
        }
    };
    Some(KeyEvent::new_with_kind(code, mods, KeyEventKind::Press))
}

/// 将一批 Win32 `KEY_EVENT_RECORD` 解码为 `crossterm::event::Event` 序列。
///
/// 同批内连续出现的可打印字符与普通换行（`> 1` 个字符）会被聚合为单条 `Event::Paste`，
/// 确保 Windows Terminal 右键 / `Ctrl+V` / `Ctrl+Shift+V` 粘贴含 `r`/`q`/`?`/`\r\n`
/// 与非 BMP emoji 的多行文本时不会误触快捷键或丢失代理对。
pub fn decode_win_key_batch(
    records: &[RawWinKeyRecord],
    decoder: &mut SurrogateDecoder,
) -> Vec<Event> {
    let mut out = Vec::new();
    let mut paste_buf = String::new();
    let mut paste_count = 0usize;

    for &record in records {
        if !record.key_down {
            let _ = decoder.feed(false, record.u_char);
            continue;
        }

        if is_modifier_vk(record.virtual_key_code) {
            continue;
        }

        let repeat = usize::from(record.repeat_count.max(1));
        let alt_gr = is_alt_gr(record.control_key_state, record.u_char);
        let mods = if alt_gr {
            KeyModifiers::NONE
        } else {
            modifiers_from_state(record.control_key_state)
        };
        let has_ctrl_or_alt =
            mods.contains(KeyModifiers::CONTROL) || mods.contains(KeyModifiers::ALT);

        // 代理对单元始终先交给 SurrogateDecoder，不提前清空 high。
        if (0xD800..=0xDFFF).contains(&record.u_char) {
            if let Some(ch) = decoder.feed(true, record.u_char) {
                for _ in 0..repeat {
                    paste_buf.push(ch);
                    paste_count += 1;
                }
            }
            continue;
        }

        // 普通换行（无 Ctrl/Alt）：放入粘贴缓冲，允许与相邻文本一起聚合为 Event::Paste。
        if !has_ctrl_or_alt
            && (record.virtual_key_code == VK_RETURN
                || record.u_char == u16::from(b'\r')
                || record.u_char == u16::from(b'\n'))
        {
            decoder.clear();
            let ch = if record.u_char == u16::from(b'\n') {
                '\n'
            } else {
                '\r'
            };
            for _ in 0..repeat {
                paste_buf.push(ch);
                paste_count += 1;
            }
            continue;
        }

        // 普通可打印字符（含 AltGr）：进入粘贴缓冲。
        if !has_ctrl_or_alt && record.u_char >= 0x20 {
            if let Some(ch) = decoder.feed(true, record.u_char) {
                for _ in 0..repeat {
                    paste_buf.push(ch);
                    paste_count += 1;
                }
            }
            continue;
        }

        // 非可打印键 / 组合键：先冲刷已积累的文本，再清空残留高代理。
        decoder.clear();
        flush_paste(&mut paste_buf, &mut paste_count, &mut out);
        if let Some(key_event) = map_non_printable_key(record) {
            for _ in 0..repeat {
                out.push(Event::Key(key_event));
            }
        }
    }

    flush_paste(&mut paste_buf, &mut paste_count, &mut out);
    out
}

#[cfg(windows)]
mod win32 {
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::io;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use crossterm::event::Event;

    use super::{decode_win_key_batch, RawWinKeyRecord, SurrogateDecoder};

    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_FAILED: u32 = 0xFFFF_FFFF;
    const KEY_EVENT: u16 = 0x0001;
    const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;
    const MAX_READ_BATCH: usize = 4096;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyEventRecord {
        b_key_down: i32,
        w_repeat_count: u16,
        w_virtual_key_code: u16,
        w_virtual_scan_code: u16,
        u_char: u16,
        dw_control_key_state: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WindowBufferSizeRecord {
        dw_size_x: i16,
        dw_size_y: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputEventUnion {
        key_event: KeyEventRecord,
        window_buffer_size_event: WindowBufferSizeRecord,
        _padding: [u8; 16],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct InputRecord {
        event_type: u16,
        _pad: u16,
        event: InputEventUnion,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn GetNumberOfConsoleInputEvents(handle: *mut c_void, number_of_events: *mut u32) -> i32;
        fn ReadConsoleInputW(
            handle: *mut c_void,
            buffer: *mut InputRecord,
            length: u32,
            number_of_events_read: *mut u32,
        ) -> i32;
    }

    struct WinInputState {
        queue: VecDeque<Event>,
        decoder: SurrogateDecoder,
    }

    impl WinInputState {
        fn new() -> Self {
            Self {
                queue: VecDeque::new(),
                decoder: SurrogateDecoder::new(),
            }
        }
    }

    fn state() -> &'static Mutex<WinInputState> {
        static STATE: OnceLock<Mutex<WinInputState>> = OnceLock::new();
        STATE.get_or_init(|| Mutex::new(WinInputState::new()))
    }

    fn flush_key_batch(keys: &mut Vec<RawWinKeyRecord>, win_state: &mut WinInputState) {
        if keys.is_empty() {
            return;
        }
        let decoded = decode_win_key_batch(keys, &mut win_state.decoder);
        win_state.queue.extend(decoded);
        keys.clear();
    }

    pub fn poll_event(timeout: Duration) -> io::Result<Option<Event>> {
        let mut win_state = state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(event) = win_state.queue.pop_front() {
            return Ok(Some(event));
        }

        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        if handle.is_null() || handle == (-1isize as *mut c_void) {
            return Err(io::Error::last_os_error());
        }

        let wait_ms = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        let wait_result = unsafe { WaitForSingleObject(handle, wait_ms) };
        if wait_result == WAIT_FAILED {
            return Err(io::Error::last_os_error());
        }
        if wait_result != WAIT_OBJECT_0 {
            return Ok(None);
        }

        let mut available: u32 = 0;
        if unsafe { GetNumberOfConsoleInputEvents(handle, &mut available) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if available == 0 {
            return Ok(None);
        }

        let to_read = (available as usize).min(MAX_READ_BATCH);
        let mut buffer = vec![
            InputRecord {
                event_type: 0,
                _pad: 0,
                event: InputEventUnion { _padding: [0; 16] },
            };
            to_read
        ];
        let mut read_count: u32 = 0;
        if unsafe {
            ReadConsoleInputW(handle, buffer.as_mut_ptr(), to_read as u32, &mut read_count)
        } == 0
        {
            return Err(io::Error::last_os_error());
        }

        let mut key_batch = Vec::with_capacity(read_count as usize);
        for record in &buffer[..read_count as usize] {
            match record.event_type {
                KEY_EVENT => {
                    let ke = unsafe { record.event.key_event };
                    key_batch.push(RawWinKeyRecord {
                        key_down: ke.b_key_down != 0,
                        repeat_count: ke.w_repeat_count,
                        virtual_key_code: ke.w_virtual_key_code,
                        u_char: ke.u_char,
                        control_key_state: ke.dw_control_key_state,
                    });
                }
                WINDOW_BUFFER_SIZE_EVENT => {
                    flush_key_batch(&mut key_batch, &mut win_state);
                    let size = unsafe { record.event.window_buffer_size_event };
                    if size.dw_size_x > 0 && size.dw_size_y > 0 {
                        win_state
                            .queue
                            .push_back(Event::Resize(size.dw_size_x as u16, size.dw_size_y as u16));
                    }
                }
                _ => {}
            }
        }
        flush_key_batch(&mut key_batch, &mut win_state);

        Ok(win_state.queue.pop_front())
    }
}

#[cfg(windows)]
pub fn poll_event(timeout: std::time::Duration) -> std::io::Result<Option<Event>> {
    win32::poll_event(timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn char_rec(key_down: bool, u_char: u16) -> RawWinKeyRecord {
        RawWinKeyRecord {
            key_down,
            repeat_count: 1,
            virtual_key_code: 0,
            u_char,
            control_key_state: 0,
        }
    }

    fn key_rec(vk: u16, u_char: u16, control_key_state: u32) -> RawWinKeyRecord {
        RawWinKeyRecord {
            key_down: true,
            repeat_count: 1,
            virtual_key_code: vk,
            u_char,
            control_key_state,
        }
    }

    #[test]
    fn surrogate_decoder_ignores_key_up_and_decodes_smile_emoji() {
        let mut decoder = SurrogateDecoder::new();
        assert_eq!(decoder.feed(true, 0xD83D), None);
        // crossterm 0.29.0 曾因未忽略此 key-up 而丢弃整个代理对。
        assert_eq!(decoder.feed(false, 0xD83D), None);
        assert_eq!(decoder.feed(true, 0xDE42), Some('🙂'));
        assert_eq!(decoder.feed(false, 0xDE42), None);
    }

    #[test]
    fn batch_paste_preserves_emoji_zwj_cjk_and_crlf_as_single_event() {
        let sample = "第一行 r q ?\r\n第二行 中文🙂🚀👨‍👩‍👧‍👦é";
        let mut records = Vec::new();
        for unit in sample.encode_utf16() {
            records.push(char_rec(true, unit));
            records.push(char_rec(false, unit));
        }

        let mut decoder = SurrogateDecoder::new();
        let events = decode_win_key_batch(&records, &mut decoder);
        assert_eq!(events, vec![Event::Paste(sample.to_string())]);
    }

    #[test]
    fn lone_high_surrogate_does_not_corrupt_following_key() {
        let mut decoder = SurrogateDecoder::new();
        let records = [
            char_rec(true, 0xD83D),
            char_rec(false, 0xD83D),
            key_rec(VK_BACK, 0x08, 0),
            char_rec(true, b'a' as u16),
        ];
        let events = decode_win_key_batch(&records, &mut decoder);
        assert_eq!(
            events,
            vec![
                Event::Key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE)),
                Event::Key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)),
            ]
        );
    }

    #[test]
    fn maps_shortcuts_navigation_and_alt_gr() {
        let records = [
            key_rec(VK_F1, 0, 0),
            key_rec(VK_OEM_2, 0x1F, LEFT_CTRL_PRESSED),
            key_rec(VK_OEM_2, b'?' as u16, LEFT_CTRL_PRESSED | SHIFT_PRESSED),
            key_rec(0, 0x1F, LEFT_CTRL_PRESSED),
            key_rec(VK_TAB, 0x09, 0),
            key_rec(VK_TAB, 0x09, SHIFT_PRESSED),
            key_rec(b'R' as u16, 0x12, LEFT_CTRL_PRESSED),
            key_rec(b'E' as u16, 0x05, LEFT_CTRL_PRESSED),
            key_rec(b'P' as u16, 0x10, LEFT_CTRL_PRESSED),
            key_rec(b'S' as u16, 0x13, LEFT_CTRL_PRESSED),
            key_rec(b'X' as u16, 0x18, LEFT_CTRL_PRESSED),
            key_rec(b'Q' as u16, 0x11, LEFT_CTRL_PRESSED),
            key_rec(VK_RETURN, 0x0D, LEFT_CTRL_PRESSED),
            key_rec(VK_LEFT, 0, 0),
            key_rec(0, b'@' as u16, LEFT_CTRL_PRESSED | RIGHT_ALT_PRESSED),
        ];
        let mut decoder = SurrogateDecoder::new();
        let events = decode_win_key_batch(&records, &mut decoder);
        assert_eq!(
            events,
            vec![
                Event::Key(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
                Event::Key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(
                    KeyCode::Char('?'),
                    KeyModifiers::CONTROL | KeyModifiers::SHIFT
                )),
                Event::Key(KeyEvent::new(KeyCode::Char('\x1f'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)),
                Event::Key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT)),
                Event::Key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL)),
                Event::Key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)),
                Event::Key(KeyEvent::new(KeyCode::Char('@'), KeyModifiers::NONE)),
            ]
        );
    }
}
