use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::core::{PCWSTR, Interface, BSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, Shell_NotifyIconW, ShellLink, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAYICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

pub const WM_APP_SCREEN_OFF: u32 = WM_APP + 100;
pub const WM_APP_RECONFIGURE: u32 = WM_APP + 101;
pub const WM_APP_SHOW_MENU: u32 = WM_APP + 102;

pub const MSG_WINDOW_CLASS: &str = "ScreenOfferMsg";

const IDM_SCREEN_OFF: usize = 1001;
const IDM_EXIT: usize = 1002;
const IDM_AUTOSTART: usize = 1003;
const IDM_RECONFIGURE: usize = 1004;

// Embedded ICO file
const MONITOR_ICO: &[u8] = include_bytes!("../assets/monitor.ico");

// Stored handles
static MSG_HWND: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static MONITOR_ICON_HANDLE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

fn store_ptr(slot: &AtomicPtr<c_void>, ptr: *mut c_void) {
    slot.store(ptr, Ordering::Release);
}

fn load_ptr(slot: &AtomicPtr<c_void>) -> *mut c_void {
    slot.load(Ordering::Acquire)
}

fn load_msg_hwnd() -> HWND {
    HWND(load_ptr(&MSG_HWND))
}

/// Create tray icon and hidden message window.
pub fn setup() {
    let icon = load_icon_from_ico(MONITOR_ICO);
    store_ptr(&MONITOR_ICON_HANDLE, icon.0);

    let hwnd = create_message_window();
    store_ptr(&MSG_HWND, hwnd.0);
    add_tray_icon(hwnd);
}

/// Remove tray icon and clean up.
pub fn cleanup() {
    let hwnd = load_msg_hwnd();
    if !hwnd.0.is_null() {
        remove_tray_icon(hwnd);
    }
}

/// Load an HICON from embedded ICO file bytes.
fn load_icon_from_ico(ico_data: &[u8]) -> HICON {
    let count = u16::from_le_bytes([ico_data[4], ico_data[5]]) as usize;
    let target_size: u8 = 16;

    let mut best_offset: u32 = 0;
    let mut best_size: u32 = 0;
    let mut best_w: u8 = 255;

    for i in 0..count {
        let entry_base = 6 + i * 16;
        let w = ico_data[entry_base];
        let data_size = u32::from_le_bytes([
            ico_data[entry_base + 8],
            ico_data[entry_base + 9],
            ico_data[entry_base + 10],
            ico_data[entry_base + 11],
        ]);
        let data_offset = u32::from_le_bytes([
            ico_data[entry_base + 12],
            ico_data[entry_base + 13],
            ico_data[entry_base + 14],
            ico_data[entry_base + 15],
        ]);

        let actual_w = if w == 0 { 255 } else { w };
        if actual_w == target_size
            || (best_w != target_size && actual_w < best_w && actual_w >= target_size)
            || (best_w != target_size && best_w < target_size && actual_w > best_w)
        {
            best_w = actual_w;
            best_offset = data_offset;
            best_size = data_size;
        }
    }

    let image_data = &ico_data[best_offset as usize..(best_offset + best_size) as usize];

    unsafe {
        CreateIconFromResourceEx(
            image_data,
            true,
            0x00030000,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
        .expect("Failed to load icon from embedded ICO")
    }
}

fn create_message_window() -> HWND {
    unsafe {
        let class_name = wide_str(MSG_WINDOW_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let parent = HWND(-3isize as *mut c_void); // HWND_MESSAGE
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            None,
            None,
        )
        .expect("Failed to create message window")
    }
}

fn add_tray_icon(hwnd: HWND) {
    let icon = HICON(load_ptr(&MONITOR_ICON_HANDLE));
    let tip_text = "Screen Offer";

    let mut tip = [0u16; 128];
    let tip_utf16: Vec<u16> = tip_text.encode_utf16().collect();
    tip[..tip_utf16.len()].copy_from_slice(&tip_utf16);

    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: icon,
        szTip: tip,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn startup_shortcut_path() -> PathBuf {
    let appdata = dirs::config_dir().expect("Failed to find APPDATA");
    appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join("ScreenOffer.lnk")
}

fn is_autostart_enabled() -> bool {
    startup_shortcut_path().exists()
}

fn set_autostart(enable: bool) {
    let shortcut_path = startup_shortcut_path();
    if enable {
        let exe_path = std::env::current_exe().expect("Failed to get current exe path");
        let exe_dir = exe_path.parent().expect("Failed to get exe directory");

        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

            let result: Result<(), windows::core::Error> = (|| {
                let shell_link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;

                let exe_wide = wide_str(&exe_path.to_string_lossy());
                shell_link.SetPath(PCWSTR(exe_wide.as_ptr()))?;

                let dir_wide = wide_str(&exe_dir.to_string_lossy());
                shell_link.SetWorkingDirectory(PCWSTR(dir_wide.as_ptr()))?;

                let persist_file: IPersistFile = shell_link.cast()?;
                let link_wide = BSTR::from(shortcut_path.to_string_lossy().as_ref());
                persist_file.Save(&link_wide, true)?;

                Ok(())
            })();

            CoUninitialize();

            if let Err(e) = result {
                eprintln!("Failed to create startup shortcut: {e}");
            }
        }
    } else {
        let _ = std::fs::remove_file(&shortcut_path);
    }
}

pub fn show_context_menu() {
    let hwnd = load_msg_hwnd();
    unsafe {
        let hmenu = CreatePopupMenu().expect("Failed to create popup menu");

        let off_text = wide_str("Turn Off Screen");
        let reconfig_text = wide_str("Change Hotkey");
        let autostart_text = wide_str("Start with Windows");
        let exit_text = wide_str("Exit");

        let _ = AppendMenuW(hmenu, MF_STRING, IDM_SCREEN_OFF, PCWSTR(off_text.as_ptr()));

        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

        let _ = AppendMenuW(hmenu, MF_STRING, IDM_RECONFIGURE, PCWSTR(reconfig_text.as_ptr()));

        let autostart_flags = if is_autostart_enabled() {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING | MF_UNCHECKED
        };
        let _ = AppendMenuW(
            hmenu,
            autostart_flags,
            IDM_AUTOSTART,
            PCWSTR(autostart_text.as_ptr()),
        );

        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(hmenu, MF_STRING, IDM_EXIT, PCWSTR(exit_text.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);

        let _ = SetForegroundWindow(hwnd);

        let _ = TrackPopupMenu(
            hmenu,
            TPM_BOTTOMALIGN | TPM_LEFTALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );

        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));

        let _ = DestroyMenu(hmenu);
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAYICON => {
            let event = lparam.0 as u32;
            match event {
                WM_LBUTTONUP => {
                    unsafe {
                        let _ =
                            PostMessageW(Some(hwnd), WM_APP_SCREEN_OFF, WPARAM(0), LPARAM(0));
                    }
                }
                WM_RBUTTONUP => {
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_APP_SHOW_MENU, WPARAM(0), LPARAM(0));
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                IDM_SCREEN_OFF => {
                    unsafe {
                        let _ =
                            PostMessageW(Some(hwnd), WM_APP_SCREEN_OFF, WPARAM(0), LPARAM(0));
                    }
                }
                IDM_RECONFIGURE => {
                    unsafe {
                        let _ =
                            PostMessageW(Some(hwnd), WM_APP_RECONFIGURE, WPARAM(0), LPARAM(0));
                    }
                }
                IDM_AUTOSTART => {
                    set_autostart(!is_autostart_enabled());
                }
                IDM_EXIT => {
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND => {
            // HWND_BROADCAST sends SC_MONITORPOWER to us too — swallow it
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
