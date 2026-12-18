use std::mem::ManuallyDrop;
use std::path::PathBuf;

use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource,
};
use windows::Win32::UI::Shell::{SHCreateDataObject, SHDoDragDrop};

use super::clipboard::{drop_files, global, preferred_drop_effect};
use crate::DragOut;

/// Drags `what` under the mouse, as Explorer drags files, until it is dropped or the drag is
/// given up: whether an app took it. Only a copy is offered, so files are never moved.
///
/// Windows runs the drag in a loop of its own until then, which keeps handling the app's
/// messages: call it while handling none, nor drawing.
pub fn drag_out(what: &DragOut) -> bool {
    let Ok(data) =
        (unsafe { SHCreateDataObject::<_, IDataObject>(None, None, None::<&IDataObject>) })
    else {
        return false;
    };
    let given = match what {
        DragOut::Text(text) => {
            let units: Vec<u8> = text
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            give(&data, CF_UNICODETEXT.0, &units)
        }
        DragOut::Files(paths) => {
            give(
                &data,
                CF_HDROP.0,
                &drop_files(paths.iter().map(PathBuf::as_path)),
            ) && give(
                &data,
                preferred_drop_effect() as u16,
                &DROPEFFECT_COPY.0.to_le_bytes(),
            )
        }
    };
    // Without a drop source of ours, the shell's: it drops on release, gives up on Escape.
    given
        && unsafe { SHDoDragDrop(None, &data, None::<&IDropSource>, DROPEFFECT_COPY) }
            .is_ok_and(|effect| effect != DROPEFFECT_NONE)
}

/// Adds `bytes` in `format` to `data`, which owns them once they are in.
fn give(data: &IDataObject, format: u16, bytes: &[u8]) -> bool {
    let Some(memory) = global(bytes) else {
        return false;
    };
    let format = FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: memory },
        pUnkForRelease: ManuallyDrop::new(None),
    };
    let given = unsafe { data.SetData(&format, &medium, true) }.is_ok();
    if !given {
        let _ = unsafe { GlobalFree(Some(memory)) };
    }
    given
}
