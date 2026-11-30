//! Windows クリップボード I/O（要件書 §5.1 / NFR-04）。
//!
//! - カスタムフォーマット `AviUtl2ObjectClipboard` に UTF-8 JSON を格納。
//! - 設定が ON のときは `CF_UNICODETEXT` にもエイリアス本文を併記（他ツール連携用）。
//! - `OpenClipboard` に失敗したら数十 ms 間隔で数回リトライしてから諦める。
//! - 開いたら必ず閉じる（RAII: `ClipboardGuard`）。
//!
//! 注意: 本モジュールは windows クレート 0.58 を前提に記述しているが、
//!       まだ実機ビルド/検証をしていない。spike で API シグネチャを確定させること。

use std::{thread, time::Duration};

use anyhow::{bail, Context, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const OPEN_RETRY: u32 = 8;
const OPEN_RETRY_INTERVAL_MS: u64 = 25;

/// 登録済みカスタムフォーマット ID を返す（同一セッションの全プロセスで同じ ID）。
pub fn custom_format_id() -> Result<u32> {
    let wide = to_wide(super::payload::CLIPBOARD_FORMAT_NAME);
    // Safety: 有効な NUL 終端ワイド文字列を渡している。
    let id = unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) };
    if id == 0 {
        bail!("RegisterClipboardFormatW failed");
    }
    Ok(id)
}

/// クリップボードを開いた状態を表す RAII ガード。drop で必ず `CloseClipboard`。
struct ClipboardGuard;

impl ClipboardGuard {
    fn open() -> Result<Self> {
        for attempt in 0..OPEN_RETRY {
            // Safety: HWND(0) は現在のタスクに関連付ける標準的な使い方。
            let ok = unsafe { OpenClipboard(HWND(std::ptr::null_mut())) };
            if ok.is_ok() {
                return Ok(ClipboardGuard);
            }
            if attempt + 1 < OPEN_RETRY {
                thread::sleep(Duration::from_millis(OPEN_RETRY_INTERVAL_MS));
            }
        }
        bail!("OpenClipboard failed after {OPEN_RETRY} attempts (locked by another process)")
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // Safety: open() 成功後にのみ生成される。
        let _ = unsafe { CloseClipboard() };
    }
}

/// カスタムフォーマット（JSON）を書き込む。`also_text` が Some ならテキストも併記。
pub fn write(json: &str, also_text: Option<&str>) -> Result<()> {
    let fmt = custom_format_id()?;
    let _guard = ClipboardGuard::open()?;
    // Safety: guard を保持している間のみ有効。
    unsafe { EmptyClipboard() }.context("EmptyClipboard")?;

    // カスタムフォーマット: UTF-8 バイト列をそのまま格納。
    set_bytes(fmt, json.as_bytes()).context("set custom format")?;

    if let Some(text) = also_text {
        let wide = to_wide(text);
        let bytes = bytemuck_cast_u16(&wide);
        set_bytes(CF_UNICODETEXT.0 as u32, bytes).context("set CF_UNICODETEXT")?;
    }
    Ok(())
}

/// カスタムフォーマットの JSON を読み出す。無ければ Ok(None)。
pub fn read_custom() -> Result<Option<String>> {
    let fmt = custom_format_id()?;
    // Safety: 形式問い合わせのみ。
    if unsafe { IsClipboardFormatAvailable(fmt) }.is_err() {
        return Ok(None);
    }
    let _guard = ClipboardGuard::open()?;
    let bytes = get_bytes(fmt)?;
    match bytes {
        Some(mut b) => {
            // GlobalSize は確保サイズ（NUL 終端＋アロケータ丸め）を返すため、
            // 書き込み時に付けた NUL 終端以降を切り落とす（JSON に内部 NUL は無い）。
            if let Some(nul) = b.iter().position(|&c| c == 0) {
                b.truncate(nul);
            }
            Ok(Some(String::from_utf8(b).context("custom format not UTF-8")?))
        }
        None => Ok(None),
    }
}

/// `CF_UNICODETEXT` を読み出す（FR-04 互換ペースト用）。無ければ Ok(None)。
pub fn read_text() -> Result<Option<String>> {
    // Safety: 形式問い合わせのみ。
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32) }.is_err() {
        return Ok(None);
    }
    let _guard = ClipboardGuard::open()?;
    let bytes = get_bytes(CF_UNICODETEXT.0 as u32)?;
    match bytes {
        Some(b) => Ok(Some(utf16_bytes_to_string(&b))),
        None => Ok(None),
    }
}

// --- 低レベルヘルパ -------------------------------------------------------

fn set_bytes(fmt: u32, data: &[u8]) -> Result<()> {
    unsafe {
        // NUL 終端ぶんを含めて確保（テキスト系のため終端を保証）。
        let hglobal = GlobalAlloc(GMEM_MOVEABLE, data.len() + 2)?;
        let ptr = GlobalLock(hglobal);
        if ptr.is_null() {
            bail!("GlobalLock failed");
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
        // 末尾を 0 埋め（終端）。
        *((ptr as *mut u8).add(data.len())) = 0;
        *((ptr as *mut u8).add(data.len() + 1)) = 0;
        let _ = GlobalUnlock(hglobal);
        // SetClipboardData 成功後はメモリ所有権が OS へ移る。
        SetClipboardData(fmt, HANDLE(hglobal.0)).context("SetClipboardData")?;
    }
    Ok(())
}

fn get_bytes(fmt: u32) -> Result<Option<Vec<u8>>> {
    unsafe {
        let handle = match GetClipboardData(fmt) {
            Ok(h) if !h.is_invalid() => h,
            _ => return Ok(None),
        };
        let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
        let size = GlobalSize(hglobal);
        if size == 0 {
            return Ok(Some(Vec::new()));
        }
        let ptr = GlobalLock(hglobal);
        if ptr.is_null() {
            bail!("GlobalLock failed on read");
        }
        let slice = std::slice::from_raw_parts(ptr as *const u8, size);
        let out = slice.to_vec();
        let _ = GlobalUnlock(hglobal);
        Ok(Some(out))
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn bytemuck_cast_u16(v: &[u16]) -> &[u8] {
    // 手動キャスト（bytemuck 非依存）。
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) }
}

fn utf16_bytes_to_string(b: &[u8]) -> String {
    let u16s: Vec<u16> = b
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&u16s)
}
