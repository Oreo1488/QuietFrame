//! File-copy clipboard data in the same format understood by Explorer.
use crate::win::data;
use anyhow::{ensure, Context, Result};
use std::{os::windows::ffi::OsStrExt, ptr};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*, Ole::CF_HDROP},
    UI::Shell::DROPFILES,
};

struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            GlobalFree(self.0);
        }
    }
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

pub(super) fn copy_log(owner: HWND) -> Result<()> {
    let file = data("journal.txt");
    let info = file.metadata().context("Файл журнала пока не создан")?;
    ensure!(
        file.is_absolute() && info.is_file() && info.len() > 0,
        "Журнал пока пуст."
    );
    let path: Vec<_> = file.as_os_str().encode_wide().chain([0, 0]).collect();
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        pt: POINT { x: 0, y: 0 },
        fNC: 0,
        fWide: 1,
    };
    unsafe {
        let block = Block(GlobalAlloc(
            GMEM_MOVEABLE,
            size_of::<DROPFILES>() + path.len() * 2,
        ));
        ensure!(!block.0.is_null(), "Недостаточно памяти для копирования.");
        let raw = GlobalLock(block.0).cast::<DROPFILES>();
        ensure!(
            !raw.is_null(),
            "Не удалось подготовить файл для копирования."
        );
        raw.write(header);
        ptr::copy_nonoverlapping(path.as_ptr(), raw.add(1).cast::<u16>(), path.len());
        GlobalUnlock(block.0);
        ensure!(
            OpenClipboard(owner) != 0,
            "Буфер обмена занят. Попробуйте ещё раз."
        );
        let _clipboard = Clipboard;
        ensure!(
            EmptyClipboard() != 0 && !SetClipboardData(u32::from(CF_HDROP), block.0).is_null(),
            "Не удалось скопировать файл журнала."
        );
        // The clipboard takes ownership only after successful SetClipboardData.
        std::mem::forget(block);
    }
    Ok(())
}
