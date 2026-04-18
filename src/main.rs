#![windows_subsystem = "windows"]

mod config;
mod hotkey;
mod tray;

use std::io::{self, Write};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Console::{AllocConsole, FreeConsole};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostMessageW, MSG, WM_HOTKEY, WM_SYSCOMMAND,
};

const HOTKEY_SCREEN_OFF: i32 = 1;
const SC_MONITORPOWER: usize = 0xF170;
const HWND_BROADCAST: HWND = HWND(0xFFFF as *mut _);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        if args[1] == "off" {
            turn_off_screen();
        } else {
            eprintln!("Usage: screen-offer.exe [off]");
        }
        return;
    }

    let cfg = match config::load() {
        Some(cfg) => cfg,
        None => {
            unsafe { let _ = AllocConsole(); }
            println!("No config found. Running first-time setup...\n");
            let result = run_setup();
            unsafe { let _ = FreeConsole(); }
            match result {
                Some(cfg) => cfg,
                None => return,
            }
        }
    };

    if hotkey::register(&cfg.hotkey).is_err() {
        return;
    }

    tray::setup();

    loop {
        let reconfigure = unsafe {
            let mut msg = MSG::default();
            let mut reconf = false;
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                match msg.message {
                    WM_HOTKEY => match msg.wParam.0 as i32 {
                        HOTKEY_SCREEN_OFF => turn_off_screen(),
                        _ => {}
                    },
                    tray::WM_APP_SCREEN_OFF => turn_off_screen(),
                    tray::WM_APP_SHOW_MENU => tray::show_context_menu(),
                    tray::WM_APP_RECONFIGURE => {
                        reconf = true;
                        break;
                    }
                    _ => {
                        DispatchMessageW(&msg);
                    }
                }
            }
            reconf
        };

        if !reconfigure {
            break; // WM_QUIT
        }

        // Reconfigure: clean up, delete config, restart the exe, exit this instance
        tray::cleanup();
        hotkey::unregister();
        let _ = std::fs::remove_file(config::config_path());
        let exe = std::env::current_exe().expect("Failed to get exe path");
        let _ = std::process::Command::new(exe).spawn();
        return;
    }

    tray::cleanup();
    hotkey::unregister();
}

/// Send SC_MONITORPOWER to turn off all displays.
/// Displays wake on any key press or mouse movement.
fn turn_off_screen() {
    unsafe {
        // lParam 2 = power off. Use PostMessageW to avoid blocking the message loop.
        let _ = PostMessageW(
            Some(HWND_BROADCAST),
            WM_SYSCOMMAND,
            WPARAM(SC_MONITORPOWER),
            LPARAM(2),
        );
    }
}

fn run_setup() -> Option<config::Config> {
    let hotkey_str = prompt_hotkey()?;

    let cfg = config::Config {
        hotkey: hotkey_str,
    };

    config::save(&cfg);
    println!("\nConfig saved. Hotkey: {}", cfg.hotkey);

    Some(cfg)
}

fn prompt_hotkey() -> Option<String> {
    loop {
        print!("Enter hotkey (default: Ctrl+Shift+`): ");
        io::stdout().flush().ok()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input).ok()?;
        let input = input.trim();

        let hotkey_str = if input.is_empty() {
            "Ctrl+Shift+`".to_string()
        } else {
            input.to_string()
        };

        match hotkey::parse_hotkey(&hotkey_str) {
            Ok(_) => return Some(hotkey_str),
            Err(e) => {
                eprintln!("Invalid hotkey '{}': {}", hotkey_str, e);
                eprintln!("Format: Modifier+Modifier+Key (e.g. Ctrl+Alt+M, Ctrl+Shift+F1)");
            }
        }
    }
}
