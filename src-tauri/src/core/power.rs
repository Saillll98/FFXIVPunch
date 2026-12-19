/// Windows 电源与关机事件监听器：
/// 在后台独立线程创建一个隐藏消息窗口，监听系统睡眠/休眠 (`WM_POWERBROADCAST` / `PBT_APMSUSPEND`)
/// 及关机/注销 (`WM_QUERYENDSESSION` / `WM_ENDSESSION`)，及时通知状态机闭合当前在线会话。
pub fn spawn_power_listener<F>(on_suspend_or_shutdown: F)
where
    F: Fn(&'static str) + Send + Sync + 'static,
{
    #[cfg(target_os = "windows")]
    {
        spawn_windows_power_listener(on_suspend_or_shutdown);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = on_suspend_or_shutdown;
    }
}

#[cfg(target_os = "windows")]
fn spawn_windows_power_listener<F>(callback: F)
where
    F: Fn(&'static str) + Send + Sync + 'static,
{
    use std::sync::OnceLock;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, MSG, PBT_APMSUSPEND, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ENDSESSION,
        WM_POWERBROADCAST, WM_QUERYENDSESSION, WNDCLASSW,
    };

    static POWER_CALLBACK: OnceLock<Box<dyn Fn(&'static str) + Send + Sync>> = OnceLock::new();
    let _ = POWER_CALLBACK.set(Box::new(callback));

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_POWERBROADCAST if wparam.0 as u32 == PBT_APMSUSPEND => {
                if let Some(cb) = POWER_CALLBACK.get() {
                    cb("system_suspend");
                }
                LRESULT(1)
            }
            WM_QUERYENDSESSION => {
                if let Some(cb) = POWER_CALLBACK.get() {
                    cb("system_shutdown");
                }
                LRESULT(1)
            }
            WM_ENDSESSION if wparam.0 != 0 => {
                if let Some(cb) = POWER_CALLBACK.get() {
                    cb("system_endsession");
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    std::thread::spawn(|| unsafe {
        let Ok(hmodule) = GetModuleHandleW(None) else {
            return;
        };
        let class_name = w!("FFXIVPunchPowerListenerClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hmodule.into(),
            lpszClassName: class_name,
            ..Default::default()
        };

        let _ = RegisterClassW(&wc);

        let Ok(_hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("FFXIVPunchPowerListener"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            hmodule,
            None,
        ) else {
            return;
        };

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
