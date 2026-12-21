//! 终端剪贴板：基于 OSC 52 转义序列，无需额外系统依赖。
//!
//! 大多数现代终端（Windows Terminal、kitty、alacritty、wezterm 等）支持
//! OSC 52；不支持或禁用该序列的终端会在写入后由用户粘贴得到空内容，
//! 属于可接受的降级行为。超长输出直接拒绝，避免超过终端解析缓冲。

use std::io::Write;

/// 标准 base64 字母表。
const BASE64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 允许复制的最大原始字节数。多数终端对 OSC 52 载荷有约 100 KB 的上限，
/// 这里取更保守的 48 KB（编码后 64 KB），确保常见模拟器都能接收。
pub const MAX_CLIPBOARD_BYTES: usize = 48 * 1024;

/// 纯函数 base64 编码（带填充），便于测试且避免引入新依赖。
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_TABLE[(triple >> 18) as usize & 63] as char);
        out.push(BASE64_TABLE[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64_TABLE[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64_TABLE[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// 将文本编码为完整的 OSC 52 序列；超出大小限制时返回 None。
pub fn encode_osc52(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() > MAX_CLIPBOARD_BYTES {
        return None;
    }
    Some(format!("\x1b]52;c;{}\x07", base64_encode(bytes)))
}

/// 把 OSC 52 序列写入任意 writer（可注入，便于测试）。
pub fn copy_to(writer: &mut impl Write, text: &str) -> Result<(), String> {
    let sequence = encode_osc52(text).ok_or_else(|| {
        format!(
            "输出过大（{} 字节），终端剪贴板最多支持 {} 字节",
            text.len(),
            MAX_CLIPBOARD_BYTES
        )
    })?;
    writer
        .write_all(sequence.as_bytes())
        .and_then(|()| writer.flush())
        .map_err(|error| format!("写入剪贴板序列失败：{error}"))
}

/// 复制结果所采用的底层机制，用于状态栏给出准确提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyMethod {
    /// Windows 原生剪贴板（CF_UNICODETEXT / UTF-16LE，完整保留 CJK 与 emoji 代理对）。
    #[cfg_attr(not(windows), allow(dead_code))]
    NativeWindows,
    /// 终端 OSC 52 转义序列。
    Osc52,
}

/// 将 UTF-8 字符串编码为带 NUL 结尾的 UTF-16 单元序列（供 Win32 CF_UNICODETEXT 使用）。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn encode_utf16_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 从带可选 NUL 结尾的 UTF-16 单元序列解码为 UTF-8 字符串。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn decode_utf16_nul(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::ptr;

    use super::{decode_utf16_nul, encode_utf16_nul, MAX_CLIPBOARD_BYTES};

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const OPEN_CLIPBOARD_RETRIES: usize = 5;
    const OPEN_CLIPBOARD_RETRY_DELAY_MS: u64 = 10;

    fn open_clipboard_with_retry() -> bool {
        for attempt in 0..OPEN_CLIPBOARD_RETRIES {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return true;
            }
            if attempt + 1 < OPEN_CLIPBOARD_RETRIES {
                std::thread::sleep(std::time::Duration::from_millis(
                    OPEN_CLIPBOARD_RETRY_DELAY_MS,
                ));
            }
        }
        false
    }

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn GetClipboardData(format: u32) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        if text.len() > MAX_CLIPBOARD_BYTES {
            return Err(format!(
                "输出过大（{} 字节），剪贴板最多支持 {} 字节",
                text.len(),
                MAX_CLIPBOARD_BYTES
            ));
        }
        let utf16 = encode_utf16_nul(text);
        let byte_len = utf16.len() * std::mem::size_of::<u16>();
        unsafe {
            if !open_clipboard_with_retry() {
                return Err("无法打开 Windows 剪贴板".to_string());
            }
            if EmptyClipboard() == 0 {
                CloseClipboard();
                return Err("无法清空 Windows 剪贴板".to_string());
            }
            let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
            if hmem.is_null() {
                CloseClipboard();
                return Err("分配剪贴板内存失败".to_string());
            }
            let dest = GlobalLock(hmem) as *mut u16;
            if dest.is_null() {
                GlobalFree(hmem);
                CloseClipboard();
                return Err("锁定剪贴板内存失败".to_string());
            }
            ptr::copy_nonoverlapping(utf16.as_ptr(), dest, utf16.len());
            GlobalUnlock(hmem);
            let result = SetClipboardData(CF_UNICODETEXT, hmem);
            CloseClipboard();
            if result.is_null() {
                GlobalFree(hmem);
                return Err("写入 Windows 剪贴板失败".to_string());
            }
        }
        Ok(())
    }

    pub fn read_text() -> Result<Option<String>, String> {
        unsafe {
            if !open_clipboard_with_retry() {
                return Err("无法打开 Windows 剪贴板".to_string());
            }
            let hmem = GetClipboardData(CF_UNICODETEXT);
            if hmem.is_null() {
                CloseClipboard();
                return Ok(None);
            }
            let size = GlobalSize(hmem);
            let unit_len = size / std::mem::size_of::<u16>();
            let src = GlobalLock(hmem) as *const u16;
            if src.is_null() || unit_len == 0 {
                if !src.is_null() {
                    GlobalUnlock(hmem);
                }
                CloseClipboard();
                return Ok(None);
            }
            let slice = std::slice::from_raw_parts(src, unit_len);
            let text = decode_utf16_nul(slice);
            GlobalUnlock(hmem);
            CloseClipboard();
            Ok(Some(text))
        }
    }
}

/// 复制到系统剪贴板：Windows 优先使用原生 CF_UNICODETEXT（完整支持 emoji），
/// 失败时回退 OSC 52；非 Windows 使用 OSC 52。
pub fn copy_to_clipboard(text: &str) -> Result<CopyMethod, String> {
    #[cfg(windows)]
    {
        if win32::write_text(text).is_ok() {
            return Ok(CopyMethod::NativeWindows);
        }
    }
    copy_to(&mut std::io::stdout().lock(), text)?;
    Ok(CopyMethod::Osc52)
}

/// 从系统剪贴板读取文本（仅 Windows 原生支持，用于终端未转发 Event::Paste 时的 Ctrl+V 兜底）。
pub fn read_from_clipboard() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        win32::read_text()
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64_preserves_utf8_multibyte_roundtrip_via_decode_shape() {
        // 中文字符是 3 字节 UTF-8；编码长度必须是 4 的倍数。
        let encoded = base64_encode("中文".as_bytes());
        assert_eq!(encoded.len() % 4, 0);
        assert!(!encoded.contains(' '));
    }

    #[test]
    fn osc52_sequence_wraps_base64_payload() {
        let sequence = encode_osc52("在LeanCloud上").expect("small text should fit");
        assert!(sequence.starts_with("\x1b]52;c;"));
        assert!(sequence.ends_with('\x07'));
        assert!(sequence.contains(base64_encode("在LeanCloud上".as_bytes()).as_str()));
    }

    #[test]
    fn oversized_payload_is_rejected_not_written() {
        let oversized = "a".repeat(MAX_CLIPBOARD_BYTES + 1);
        assert!(encode_osc52(&oversized).is_none());
        let mut sink = Vec::new();
        let error = copy_to(&mut sink, &oversized).expect_err("oversized copy must fail");
        assert!(error.contains("输出过大"));
        assert!(sink.is_empty());
    }

    #[test]
    fn copy_writes_full_sequence_to_writer() {
        let mut sink = Vec::new();
        copy_to(&mut sink, "hi").expect("copy should succeed");
        assert_eq!(sink, encode_osc52("hi").unwrap().into_bytes());
    }

    #[test]
    fn osc52_preserves_multibyte_emoji_utf8() {
        let sample = "中文🙂🚀👨‍👩‍👧‍👦é";
        let encoded = base64_encode(sample.as_bytes());
        assert_eq!(encoded.len() % 4, 0);
        let sequence = encode_osc52(sample).expect("emoji text should fit");
        assert_eq!(sequence, format!("\x1b]52;c;{encoded}\x07"));
    }

    #[test]
    fn utf16_nul_roundtrips_cjk_and_surrogate_pair_emoji() {
        let sample = "第一行 r q ?\n第二行 中文🙂🚀👨‍👩‍👧‍👦é";
        let encoded = encode_utf16_nul(sample);
        assert_eq!(encoded.last(), Some(&0));
        assert_eq!(decode_utf16_nul(&encoded), sample);
    }
}
