//! The Windows script's one part that has to run inside the process: composition through the input-method
//! manager, as a Japanese input method drives it. Everything else is done from outside by windows/run.ps1.
use crate::say;
use windows_sys::Win32::UI::Input::Ime::{CPS_COMPLETE, ImmGetContext, ImmNotifyIME, ImmReleaseContext, ImmSetCompositionStringW, NI_COMPOSITIONSTR, SCS_SETSTR};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ActivateKeyboardLayout, KLF_ACTIVATE, LoadKeyboardLayoutW};
use winit::{raw_window_handle::{HasWindowHandle, RawWindowHandle}, window::Window};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn step(i: usize, w: &Window) {
    let RawWindowHandle::Win32(h) = w.window_handle().unwrap().as_raw() else { return };
    let hwnd = h.hwnd.get() as _;
    let set = |t: &str| unsafe { let c = ImmGetContext(hwnd); if c.is_null() { say("no input context", &[]); return; } let s = wide(t); let ok = ImmSetCompositionStringW(c, SCS_SETSTR, s.as_ptr().cast(), ((s.len() - 1) * 2) as u32, std::ptr::null(), 0); say("composition set", &[("text", t.into()), ("accepted", (ok != 0).to_string())]); ImmReleaseContext(hwnd, c); };
    match i {
        8 => unsafe { let l = LoadKeyboardLayoutW(wide("00000411").as_ptr(), KLF_ACTIVATE); ActivateKeyboardLayout(l, 0); say("step", &[("doing", "Japanese: the system's own input method".into()), ("layout", format!("{:x}", l as usize))]); },
        12 => set("に"),
        14 => set("にほん"),
        16 => set("日本"),
        18 => unsafe { let c = ImmGetContext(hwnd); let ok = ImmNotifyIME(c, NI_COMPOSITIONSTR, CPS_COMPLETE, 0); say("composition finished", &[("accepted", (ok != 0).to_string())]); ImmReleaseContext(hwnd, c); },
        _ => {}
    }
}
