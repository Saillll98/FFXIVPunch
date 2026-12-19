/// 零侵入进程检测器：仅调用标准只读 Win32 Toolhelp32 API 枚举进程名，无需管理员权限。
/// 若检测到目标列表中任意进程运行（支持多开去重，只要 >= 1 个即视为在线），返回首个命中的进程名。
pub fn detect_running_game_process(target_names: &[String]) -> Option<String> {
    if target_names.is_empty() {
        return None;
    }

    let normalized_targets: Vec<String> = target_names
        .iter()
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect();

    if normalized_targets.is_empty() {
        return None;
    }

    detect_windows_process(&normalized_targets)
}

#[cfg(target_os = "windows")]
fn detect_windows_process(normalized_targets: &[String]) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        let mut matched: Option<String> = None;

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let lower = exe_name.to_ascii_lowercase();

                if normalized_targets.iter().any(|t| t == &lower) {
                    matched = Some(exe_name);
                    break;
                }

                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }

        let _ = CloseHandle(snapshot);
        matched
    }
}

#[cfg(not(target_os = "windows"))]
fn detect_windows_process(_normalized_targets: &[String]) -> Option<String> {
    None
}
