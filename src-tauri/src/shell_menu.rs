//! Windows 资源管理器右键「在 SnailSSH 中打开」。
//!
//! 菜单写在当前用户注册表，不进 settings.json：界面上的开/关以注册表为准，
//! 否则升级换了 exe 路径、或用户手工删过键，设置文件仍会显示已启用。
//! 文件夹用 `%1`，空白处必须用 `%V`（`%1` 在空白处是空的）。
//! 空白处路径若以 `\` 结尾，`"%V"` 会被命令行解析成多一个引号。这里不改注册表写法，
//! 收到参数后去掉那个引号；只剩盘符时再补回根目录的反斜杠。
//! 启动参数只负责把目录交给已经在跑的进程；真正开终端仍走原来的本地 shell。

use serde::Serialize;
use std::collections::VecDeque;
use tauri::{AppHandle, Emitter, Manager, Runtime};

#[cfg(windows)]
use std::path::Path;

pub const EXPLORER_LAUNCH_EVENT: &str = "explorer-launch";
const MENU_LABEL: &str = "在 SnailSSH 中打开";
const DIR_REL: &str = r"Software\Classes\Directory\shell\SnailSSH";
const BG_REL: &str = r"Software\Classes\Directory\Background\shell\SnailSSH";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSnapshot {
    pub directory_present: bool,
    pub directory_command: Option<String>,
    pub background_present: bool,
    pub background_command: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShellMenuStatus {
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub note: String,
}

/// 启动时前端还没订阅事件，通知先排队；事件只用来叫醒前端来取。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExplorerLaunchNotice {
    Open { path: String },
    Error { message: String },
}

#[derive(Default)]
pub struct ExplorerLaunchQueue {
    notices: parking_lot::Mutex<VecDeque<ExplorerLaunchNotice>>,
}

impl ExplorerLaunchQueue {
    pub fn push(&self, notice: ExplorerLaunchNotice) {
        self.notices.lock().push_back(notice);
    }

    pub fn take_all(&self) -> Vec<ExplorerLaunchNotice> {
        self.notices.lock().drain(..).collect()
    }
}

pub fn status() -> ShellMenuStatus {
    #[cfg(windows)]
    {
        windows_status()
    }
    #[cfg(not(windows))]
    {
        ShellMenuStatus {
            supported: false,
            enabled: false,
            installed: false,
            note: "仅 Windows 资源管理器支持此右键菜单".into(),
        }
    }
}

pub fn set_enabled(enabled: bool) -> Result<ShellMenuStatus, String> {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if enabled {
            let exe = current_exe_path()?;
            // 先校验，避免只写成一半。
            let _ = shell_command(&exe, "%1")?;
            write_verb(&hkcu, DIR_REL, &exe, "%1")?;
            write_verb(&hkcu, BG_REL, &exe, "%V")?;
        } else {
            delete_tree(&hkcu, DIR_REL)?;
            delete_tree(&hkcu, BG_REL)?;
        }
        Ok(status())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("仅 Windows 资源管理器支持此右键菜单".into())
    }
}

/// 首次启动读自己的参数；已经在跑时由单实例回调把第二个进程的参数交进来。
pub fn deliver<R: Runtime>(app: &AppHandle<R>, args: impl IntoIterator<Item = impl AsRef<str>>) {
    let folders = match extract_open_folders(args) {
        Ok(folders) => folders,
        Err(message) => {
            push_notice(app, ExplorerLaunchNotice::Error { message });
            return;
        }
    };
    for raw in folders {
        match validate_launch_folder(&raw) {
            Ok(path) => push_notice(app, ExplorerLaunchNotice::Open { path }),
            Err(message) => push_notice(app, ExplorerLaunchNotice::Error { message }),
        }
    }
}

fn push_notice<R: Runtime>(app: &AppHandle<R>, notice: ExplorerLaunchNotice) {
    if let Some(queue) = app.try_state::<ExplorerLaunchQueue>() {
        queue.push(notice);
    }
    let _ = app.emit(EXPLORER_LAUNCH_EVENT, ());
}

pub fn extract_open_folders<I, S>(args: I) -> Result<Vec<String>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut folders = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg.as_ref();
        if let Some(inline) = arg.strip_prefix("--open-folder=") {
            if inline.is_empty() || inline.starts_with("--") {
                return Err("在 SnailSSH 中打开：缺少文件夹路径".into());
            }
            folders.push(inline.to_string());
            continue;
        }
        if arg == "--open-folder" {
            let Some(value) = args.next() else {
                return Err("在 SnailSSH 中打开：缺少文件夹路径".into());
            };
            let value = value.as_ref();
            if value.is_empty() || value.starts_with("--") {
                return Err("在 SnailSSH 中打开：缺少文件夹路径".into());
            }
            folders.push(value.to_string());
        }
    }
    Ok(folders)
}

pub fn shell_command(exe: &str, placeholder: &str) -> Result<String, String> {
    if exe.is_empty() || exe.contains('"') || exe.contains('%') || exe.contains('\0') {
        return Err("当前程序路径无法写入右键菜单（路径中有引号或 %）".into());
    }
    if placeholder != "%1" && placeholder != "%V" {
        return Err("右键菜单占位符不正确".into());
    }
    Ok(format!("\"{exe}\" --open-folder \"{placeholder}\""))
}

pub fn commands_match(actual: &str, expected: &str) -> bool {
    actual.trim().eq_ignore_ascii_case(expected.trim())
}

pub fn normalize_folder_text(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let mut inner = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    };
    // `C:\foo\` 被解析成 `C:\foo"`。盘符根 `C:\` 会变成 `C:"`，去掉引号后要补回分隔符。
    if let Some(stripped) = inner.strip_suffix('"') {
        inner = stripped.trim().to_string();
        if inner.len() == 2 && inner.as_bytes().get(1) == Some(&b':') {
            inner.push('\\');
        }
    }
    inner = strip_trailing_seps(&inner);
    if inner.is_empty() {
        return Err("没有文件夹路径".into());
    }
    if inner.contains('\0') {
        return Err("路径含有空字节".into());
    }
    if !is_windows_absolute(&inner) {
        return Err(format!("只接受绝对路径: {inner}"));
    }
    Ok(inner)
}

fn strip_trailing_seps(path: &str) -> String {
    let mut value = path.to_string();
    while value.len() > 1 {
        let last = value.as_bytes()[value.len() - 1];
        if last != b'\\' && last != b'/' {
            break;
        }
        let next = &value[..value.len() - 1];
        // 盘符根 `C:` 和 `\\?\C:` 必须留下那条分隔符。
        if next.ends_with(':') {
            break;
        }
        value.pop();
    }
    value
}

pub fn validate_launch_folder(raw: &str) -> Result<String, String> {
    let path = normalize_folder_text(raw)?;
    #[cfg(windows)]
    {
        let candidate = Path::new(&path);
        if candidate.is_dir() {
            return Ok(path);
        }
        if candidate.is_file() {
            return Err("这不是文件夹".into());
        }
        return Err("文件夹不存在".into());
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("仅 Windows 支持从资源管理器打开文件夹".into())
    }
}

pub fn interpret(snapshot: &MenuSnapshot, exe: Option<&str>) -> ShellMenuStatus {
    let installed = snapshot.directory_present || snapshot.background_present;
    let Some(exe) = exe else {
        return ShellMenuStatus {
            supported: true,
            enabled: false,
            installed,
            note: "无法确定当前程序路径，暂时不能启用。已有菜单仍可关闭移除。".into(),
        };
    };
    let expected_dir = shell_command(exe, "%1").ok();
    let expected_bg = shell_command(exe, "%V").ok();
    let enabled = match (
        snapshot.directory_present,
        snapshot.directory_command.as_deref(),
        snapshot.background_present,
        snapshot.background_command.as_deref(),
        expected_dir.as_deref(),
        expected_bg.as_deref(),
    ) {
        (true, Some(dir), true, Some(bg), Some(expected_dir), Some(expected_bg)) => {
            commands_match(dir, expected_dir) && commands_match(bg, expected_bg)
        }
        _ => false,
    };
    let note = if enabled {
        String::new()
    } else if expected_dir.is_none() {
        "当前程序路径无法写入右键菜单（路径中有引号或 %）。已有菜单仍可关闭移除。".into()
    } else if installed {
        "右键菜单不完整，或仍指向别的程序。启用会改到当前这个 SnailSSH，关闭会移除。".into()
    } else {
        String::new()
    };
    ShellMenuStatus {
        supported: true,
        enabled,
        installed,
        note,
    }
}

fn is_windows_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return true;
    }
    let rest = if let Some(stripped) = path.strip_prefix(r"\\") {
        stripped
    } else if let Some(stripped) = path.strip_prefix("//") {
        stripped
    } else {
        return false;
    };
    match rest.find(['\\', '/']) {
        Some(index) if index > 0 && index + 1 < rest.len() => true,
        _ => false,
    }
}

#[cfg(windows)]
fn current_exe_path() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|err| format!("无法确定当前程序路径: {err}"))?;
    let text = path.to_string_lossy();
    if text.contains('\u{FFFD}') {
        return Err("当前程序路径含有无法表示的字符".into());
    }
    Ok(text.into_owned())
}

#[cfg(windows)]
fn windows_status() -> ShellMenuStatus {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let snapshot = MenuSnapshot {
        directory_present: hkcu.open_subkey(DIR_REL).is_ok(),
        directory_command: read_command(&hkcu, DIR_REL),
        background_present: hkcu.open_subkey(BG_REL).is_ok(),
        background_command: read_command(&hkcu, BG_REL),
    };
    interpret(&snapshot, current_exe_path().ok().as_deref())
}

#[cfg(windows)]
fn read_command(root: &winreg::RegKey, rel: &str) -> Option<String> {
    let key = root.open_subkey(format!(r"{rel}\command")).ok()?;
    key.get_value("").ok()
}

#[cfg(windows)]
fn write_verb(
    root: &winreg::RegKey,
    rel: &str,
    exe: &str,
    placeholder: &str,
) -> Result<(), String> {
    let command = shell_command(exe, placeholder)?;
    let (verb, _) = root
        .create_subkey(rel)
        .map_err(|err| format!("写入右键菜单失败: {err}"))?;
    verb.set_value("", &MENU_LABEL.to_string())
        .map_err(|err| format!("写入右键菜单名称失败: {err}"))?;
    verb.set_value("Icon", &exe.to_string())
        .map_err(|err| format!("写入右键菜单图标失败: {err}"))?;
    let (command_key, _) = root
        .create_subkey(format!(r"{rel}\command"))
        .map_err(|err| format!("写入右键菜单命令失败: {err}"))?;
    command_key
        .set_value("", &command)
        .map_err(|err| format!("写入右键菜单命令失败: {err}"))?;
    Ok(())
}

#[cfg(windows)]
fn is_missing_key(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::NotFound || matches!(err.raw_os_error(), Some(2 | 3))
}

#[cfg(windows)]
fn delete_tree(root: &winreg::RegKey, rel: &str) -> Result<(), String> {
    match root.delete_subkey_all(rel) {
        Ok(()) => Ok(()),
        Err(err) if is_missing_key(&err) => Ok(()),
        Err(err) => Err(format!("移除右键菜单失败: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_folder_args_and_skips_program_name() {
        let args = [
            r"C:\Program Files\SnailSSH\snail-ssh.exe",
            "--open-folder",
            r"D:\work\snail",
            r"--open-folder=E:\other",
        ];
        assert_eq!(
            extract_open_folders(args).unwrap(),
            vec![r"D:\work\snail", r"E:\other"]
        );
    }

    #[test]
    fn unrelated_args_do_not_open_a_folder() {
        assert!(extract_open_folders(["app", "--minimized"])
            .unwrap()
            .is_empty());
    }

    #[test]
    fn missing_folder_is_an_error() {
        let missing = extract_open_folders(["app", "--open-folder"]).unwrap_err();
        assert!(missing.contains("路径"));
        let flag = extract_open_folders(["app", "--open-folder", "--help"]).unwrap_err();
        assert!(flag.contains("路径"));
        let empty = extract_open_folders(["app", "--open-folder="]).unwrap_err();
        assert!(empty.contains("路径"));
    }

    #[test]
    fn command_quotes_exe_and_placeholder() {
        assert_eq!(
            shell_command(r"C:\Program Files\SnailSSH\snail-ssh.exe", "%1").unwrap(),
            r#""C:\Program Files\SnailSSH\snail-ssh.exe" --open-folder "%1""#
        );
        assert_eq!(
            shell_command(r"C:\SnailSSH\snail-ssh.exe", "%V").unwrap(),
            r#""C:\SnailSSH\snail-ssh.exe" --open-folder "%V""#
        );
        assert!(shell_command(r"C:\a%b\app.exe", "%1").is_err());
        assert!(shell_command(r#"C:\a"b\app.exe"#, "%1").is_err());
    }

    #[test]
    fn strips_wrapping_quotes_and_rejects_relative_paths() {
        assert_eq!(
            normalize_folder_text(r#"  "D:\work"  "#).unwrap(),
            r"D:\work"
        );
        assert_eq!(normalize_folder_text(r#"D:\work\""#).unwrap(), r"D:\work");
        assert_eq!(normalize_folder_text("C:\"").unwrap(), r"C:\");
        assert!(normalize_folder_text(r"\\server\share\dir").is_ok());
        assert!(normalize_folder_text("work").is_err());
        assert!(normalize_folder_text("   ").is_err());
        assert!(normalize_folder_text(r"C:work").is_err());
        assert!(normalize_folder_text(r"\\server").is_err());
    }

    #[test]
    fn enabled_only_when_both_commands_match_current_exe() {
        let exe = r"C:\SnailSSH\snail-ssh.exe";
        let snapshot = MenuSnapshot {
            directory_present: true,
            directory_command: Some(shell_command(exe, "%1").unwrap()),
            background_present: true,
            background_command: Some(shell_command(exe, "%V").unwrap()),
        };
        let enabled = interpret(&snapshot, Some(exe));
        assert!(enabled.enabled);
        assert!(enabled.installed);
        assert!(enabled.note.is_empty());

        let mut wrong_case = snapshot.clone();
        wrong_case.directory_command =
            Some(shell_command(r"c:\snailssh\snail-ssh.exe", "%1").unwrap());
        wrong_case.background_command =
            Some(shell_command(r"c:\snailssh\snail-ssh.exe", "%V").unwrap());
        assert!(interpret(&wrong_case, Some(exe)).enabled);

        let mut partial = snapshot.clone();
        partial.background_present = false;
        partial.background_command = None;
        let partial_status = interpret(&partial, Some(exe));
        assert!(!partial_status.enabled);
        assert!(partial_status.installed);
        assert!(partial_status.note.contains("不完整"));

        let absent = MenuSnapshot {
            directory_present: false,
            directory_command: None,
            background_present: false,
            background_command: None,
        };
        let off = interpret(&absent, Some(exe));
        assert!(!off.enabled);
        assert!(!off.installed);
        assert!(off.note.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn private_registry_key_roundtrip() {
        let rel = r"Software\SnailSSH\shell-menu-selftest";
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        struct Cleanup<'a>(&'a winreg::RegKey, &'a str);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                let _ = delete_tree(self.0, self.1);
            }
        }
        let _cleanup = Cleanup(&hkcu, rel);
        let exe = r"C:\Program Files\SnailSSH\snail-ssh.exe";
        write_verb(&hkcu, rel, exe, "%1").unwrap();
        let command = read_command(&hkcu, rel).expect("command value");
        assert!(commands_match(&command, &shell_command(exe, "%1").unwrap()));
        assert!(hkcu.open_subkey(rel).is_ok());
        delete_tree(&hkcu, rel).unwrap();
        assert!(read_command(&hkcu, rel).is_none());
        delete_tree(&hkcu, rel).unwrap();
    }
}
