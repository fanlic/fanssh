//! 本机终端的默认 shell 与起始目录。
//!
//! [`super::Emulator::spawn_with`] 没被显式指定 shell / 目录时（标题栏的
//! 本地 Shell 按钮、Telnet 失败回落本机那两条路）来这里补默认值：
//!
//! - **起始目录**：当前用户的 home。不补的话 ConPTY / fork 让子进程继承
//!   应用进程的当前目录 —— 从安装版或桌面快捷方式启动时那是 exe 所在目录
//!   甚至 `C:\Windows\System32`，不是用户预期落脚的地方。
//! - **默认 shell（仅 Windows）**：检测到 PowerShell 7（`pwsh.exe`）就用它，
//!   否则返回 `None`，落回 alacritty 内置的 `powershell`（Windows 自带的
//!   5.1，永远都在）。Linux / macOS 恒 `None`，登录 shell 由 alacritty 按
//!   `$SHELL` / passwd 挑，维持原行为。
//!
//! 检测只做文件系统探查（扫 PATH ＋ 几个固定安装位置），不起子进程 ——
//! `pwsh -v` 那种探法一下就是几百毫秒，堵在开终端那一帧不值得（同
//! [`super::wsl::probe_distros`] 的讲究，这里连子进程都省了）。

use std::path::PathBuf;

use alacritty_terminal::tty::Shell;

#[cfg(windows)]
use std::{ffi::OsStr, path::Path, sync::OnceLock};

/// 本机终端的默认起始目录：当前用户的 home。
///
/// home 拿不到、或拿到的路径不是现存的目录时返回 `None` —— 把不存在的
/// 目录喂给 `CreateProcessW` 会让整条 PTY 都开不出来（`ERROR_DIRECTORY`），
/// 宁可退回"继承应用当前目录"的老行为，也不能让终端打不开。
pub fn default_working_directory() -> Option<PathBuf> {
    usable_home(dirs::home_dir())
}

/// home 候选只有真是现存目录才敢用（见 [`default_working_directory`]）。
fn usable_home(candidate: Option<PathBuf>) -> Option<PathBuf> {
    candidate.filter(|path| path.is_dir())
}

/// 本机终端的默认 shell。Windows 上检测到 PowerShell 7 就返回它，
/// 否则 `None`（alacritty 落回自带的 `powershell`）；其它平台恒 `None`
/// （登录 shell）。
pub fn default_shell() -> Option<Shell> {
    #[cfg(windows)]
    {
        // 检测结果整个进程缓存一次：扫 PATH 要逐目录 stat，PATH 里若有
        // 断联的网络驱动器，一次 stat 能拖到秒级，不能每开一条终端都付
        // 一遍。会话中途装上 pwsh 7 要重启应用才生效，是可接受的取舍。
        static PWSH: OnceLock<Option<PathBuf>> = OnceLock::new();
        PWSH.get_or_init(detect_pwsh)
            .as_ref()
            .and_then(|path| shell_for(path))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// 找 PowerShell 7：先扫 PATH（用户显式摆进 PATH 的那份优先，winget /
/// scoop / choco / 商店版都靠它），再看 MSI 的固定安装位置 —— 装的时候
/// 勾掉"Add to PATH"就没有 PATH 那一份，但目录还在。
#[cfg(windows)]
fn detect_pwsh() -> Option<PathBuf> {
    if let Some(found) = std::env::var_os("PATH").and_then(|path| find_in_path(&path)) {
        return Some(found);
    }
    install_candidates(
        std::env::var_os("ProgramFiles").as_deref(),
        std::env::var_os("ProgramW6432").as_deref(),
        std::env::var_os("ProgramFiles(x86)").as_deref(),
    )
    .into_iter()
    .find(|path| path.is_file())
}

/// 在 PATH 的每一段里找 `pwsh.exe`。只认文件；空段跳过 —— 空段 join 出来
/// 是相对路径，指到应用当前目录，不该让那里偶然躺着的 pwsh.exe 截胡。
#[cfg(windows)]
fn find_in_path(path_var: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join("pwsh.exe"))
        .find(|candidate| candidate.is_file())
}

/// MSI 安装的固定位置：`<Program Files>\PowerShell\7\pwsh.exe`（7.x 各版本
/// 共用 `7` 这个目录）。三个环境变量按进程位数各有所指：64 位进程的
/// `ProgramFiles` 就是 64 位 Program Files；32 位进程的 `ProgramW6432` 才
/// 指向 64 位那份，`ProgramFiles(x86)` 则装着 x86 版的 pwsh。缺哪个跳哪个。
#[cfg(windows)]
fn install_candidates(
    program_files: Option<&OsStr>,
    program_w6432: Option<&OsStr>,
    program_files_x86: Option<&OsStr>,
) -> Vec<PathBuf> {
    [program_files, program_w6432, program_files_x86]
        .into_iter()
        .flatten()
        .map(|root| {
            Path::new(root)
                .join("PowerShell")
                .join("7")
                .join("pwsh.exe")
        })
        .collect()
}

/// 把探到的 pwsh.exe 路径包成 PTY 要跑的 [`Shell`]。
///
/// 路径必须自带引号：alacritty 的 `cmdline()` 把 program **原样**拼进
/// `CreateProcessW` 的命令行（`lpApplicationName` 传 null），带空格的
/// `C:\Program Files\PowerShell\7\pwsh.exe` 不加引号会被截成
/// `C:\Program` 去起进程。路径不是合法 UTF-8 时返回 `None`，落回 5.1。
#[cfg(windows)]
fn shell_for(path: &Path) -> Option<Shell> {
    let path = path.to_str()?;
    Some(Shell::new(format!("\"{path}\""), Vec::new()))
}

#[cfg(test)]
#[path = "tests/terminal/local_shell.rs"]
mod tests;
