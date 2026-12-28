//! The desktop shell: a window, and one command that hands calls to the core.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use maski_core::agents::Env;
use maski_core::{Error, Maski, Result, api, library, process};
use serde_json::Value;
use std::sync::{Arc, LazyLock};
use tauri::{Manager, RunEvent};

/// Opened by the first call, on its worker thread, so the window never waits for the login shell.
static CORE: LazyLock<Result<Arc<Maski>>> = LazyLock::new(|| {
    let mut env = Env::from_system().ok_or_else(|| Error::new("env.noHome", ""))?;
    process::login_path(&mut env);
    let data = library::default_data_dir(&env).ok_or_else(|| Error::new("env.noDataFolder", ""))?;
    Maski::open(env, data).map(Arc::new)
});

#[tauri::command]
async fn core(method: String, params: Value) -> Result<Value> {
    let work = move || api::call(CORE.as_ref().map_err(Clone::clone)?, &method, &params);
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| Error::new("app.crashed", e.to_string()))?
}

/// Gives the window its large icon. Tauri only sets the small one, and the taskbar then falls back to what
/// Windows remembers for this path, which after an upgrade is the previous version's icon.
#[cfg(windows)]
fn set_taskbar_icon(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, ICON_BIG, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SendMessageW, WM_SETICON,
    };
    /// Where Tauri's build puts icon.ico inside the program.
    const APP_ICON: usize = 32512;
    let Ok(hwnd) = window.hwnd() else { return };
    // SAFETY: the handle is this process's open window, and the icon is kept for as long as the process runs.
    unsafe {
        let size = GetSystemMetrics(SM_CXICON);
        let icon = LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            APP_ICON as *const u16,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        );
        if !icon.is_null() {
            SendMessageW(hwnd.0, WM_SETICON, ICON_BIG as usize, icon as isize);
        }
    }
}

fn main() {
    tauri::Builder::default()
        // First, so a second start only brings the open window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![core])
        .setup(|_app| {
            #[cfg(windows)]
            if let Some(w) = _app.get_webview_window("main") {
                set_taskbar_icon(&w);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the window could not be opened")
        .run(|_, event| {
            // Only a core that was already opened can have an agent running.
            if let (RunEvent::Exit, Some(Ok(m))) = (event, LazyLock::get(&CORE)) {
                m.stop_trials();
            }
        });
}
