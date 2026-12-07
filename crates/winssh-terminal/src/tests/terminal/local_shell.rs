use super::*;

/// 开一个一次性的空目录（照 localfs 测试的命名法），用完测试自己收走。
#[cfg(windows)]
fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("winssh-pro-pwsh-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ── 起始目录 ─────────────────────────────────────────────────────────────

#[test]
fn no_home_candidate_stays_none() {
    assert_eq!(usable_home(None), None);
}

/// 线上防的坑：把不存在的目录喂给 CreateProcessW 当 cwd，整条 PTY 都开
/// 不出来（ERROR_DIRECTORY）—— home 失效时必须退回 None（继承老行为），
/// 不能把坏路径传下去。
#[test]
fn missing_home_directory_falls_back_to_none() {
    let missing =
        std::env::temp_dir().join(format!("winssh-pro-home-missing-{}", std::process::id()));
    assert!(!missing.exists());
    assert_eq!(usable_home(Some(missing)), None);
}

#[test]
fn existing_home_directory_is_kept() {
    let root = std::env::temp_dir().join(format!("winssh-pro-home-ok-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(usable_home(Some(root.clone())), Some(root.clone()));
    std::fs::remove_dir_all(&root).unwrap();
}

/// 候选是个文件也不是目录，同样不敢用。
#[test]
fn a_file_is_not_a_home_directory() {
    let file = std::env::temp_dir().join(format!("winssh-pro-home-file-{}", std::process::id()));
    std::fs::write(&file, b"x").unwrap();
    assert_eq!(usable_home(Some(file.clone())), None);
    std::fs::remove_file(&file).unwrap();
}

// ── PowerShell 7 探测（仅 Windows）────────────────────────────────────────

/// PATH 靠后的段里有 pwsh.exe 也要找到；前面的空段与没有 pwsh 的段跳过。
#[cfg(windows)]
#[test]
fn path_scan_finds_pwsh_in_later_segment() {
    let empty = scratch_dir("path-empty");
    let with_pwsh = scratch_dir("path-hit");
    let exe = with_pwsh.join("pwsh.exe");
    std::fs::write(&exe, b"stub").unwrap();

    let path = std::env::join_paths([PathBuf::new(), empty.clone(), with_pwsh.clone()]).unwrap();
    assert_eq!(find_in_path(&path), Some(exe));

    std::fs::remove_dir_all(&with_pwsh).unwrap();
    std::fs::remove_dir_all(&empty).unwrap();
}

/// 一段里叫 pwsh.exe 的**目录**不算数，得是文件。
#[cfg(windows)]
#[test]
fn path_scan_ignores_directory_named_pwsh_exe() {
    let dir = scratch_dir("path-dir");
    std::fs::create_dir_all(dir.join("pwsh.exe")).unwrap();
    let path = std::env::join_paths([&dir]).unwrap();
    assert_eq!(find_in_path(&path), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(windows)]
#[test]
fn path_scan_without_pwsh_finds_nothing() {
    let dir = scratch_dir("path-miss");
    let path = std::env::join_paths([&dir]).unwrap();
    assert_eq!(find_in_path(&path), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// MSI 的固定位置：三个 Program Files 变量各拼出 `PowerShell\7\pwsh.exe`，
/// 缺的变量跳过；全缺就是空表。
#[cfg(windows)]
#[test]
fn install_candidates_cover_program_files_variants() {
    let candidates = install_candidates(
        Some(OsStr::new("C:\\PF")),
        Some(OsStr::new("C:\\PF64")),
        None,
    );
    assert_eq!(
        candidates,
        [
            PathBuf::from("C:\\PF\\PowerShell\\7\\pwsh.exe"),
            PathBuf::from("C:\\PF64\\PowerShell\\7\\pwsh.exe"),
        ]
    );
    assert!(install_candidates(None, None, None).is_empty());
}

/// 真机验证：照 `Emulator::spawn_with` 的拼法开一条真 PTY —— 检测到的
/// shell（带引号的完整路径）能被 CreateProcessW 起起来、home 当 cwd 被
/// 接受。环境敏感（要开得出 ConPTY / pty），平时不跑：
/// `cargo test -p winssh-terminal pty_opens -- --ignored`。
/// 2026-12 在本机（pwsh 7.7.0，WindowsApps 版）验过一次通过。
#[test]
#[ignore]
fn pty_opens_with_detected_defaults() {
    use alacritty_terminal::{event::WindowSize, tty};
    let shell = default_shell();
    let cwd = default_working_directory();
    eprintln!("detected shell: {shell:?}, cwd: {cwd:?}");
    let options = tty::Options {
        shell,
        working_directory: cwd,
        drain_on_exit: true,
        env: Default::default(),
        #[cfg(windows)]
        escape_args: false,
        #[cfg(not(windows))]
        child_signal_mask: None,
    };
    let size = WindowSize {
        num_lines: 24,
        num_cols: 80,
        cell_width: 8,
        cell_height: 16,
    };
    let pty = tty::new(&options, size, 0).expect("PTY 应能用默认 shell 与 home 开出来");
    drop(pty);
}

/// 线上防的坑：alacritty 的 cmdline() 把 program 原样拼进 CreateProcessW
/// 的命令行（lpApplicationName 为 null），`C:\Program Files\...` 不自带
/// 引号就被截成 `C:\Program` 去起进程 —— 包出来的 Shell 必须带引号。
#[cfg(windows)]
#[test]
fn shell_program_is_quoted_for_spaces() {
    let shell = shell_for(Path::new("C:\\Program Files\\PowerShell\\7\\pwsh.exe")).unwrap();
    assert_eq!(
        shell,
        Shell::new(
            "\"C:\\Program Files\\PowerShell\\7\\pwsh.exe\"".into(),
            Vec::new()
        )
    );
}
