//! 容器详情页里的纯逻辑单测（滚动贴底、指标折算、环境变量脱敏、日志筛选与时间戳切分）。

use super::*;
use gpui_kit::px;

/// 跟随只在视图贴底时继续：用户往上翻着看旧日志，新行不能把他拽回去。
///
/// 线上踩过的坑：gpui 的滚动 offset 非正（往下滚越来越负），贴底时等于
/// `-max_offset`。第一版按 `offset >= max_offset - 2px` 判断，把 max 当成了
/// 终点坐标 —— 日志一溢出屏幕就永远判不成贴底，跟随直接失效。
#[test]
fn log_follows_only_when_pinned_to_bottom() {
    // 内容还不足一屏：没有可滚的，就是贴底。
    assert!(log_at_bottom(px(0.), px(0.)));
    // 正好滚到底。
    assert!(log_at_bottom(px(-480.), px(480.)));
    // 差几个像素也算贴底，排版取整不该让跟随抖掉。
    assert!(log_at_bottom(px(-478.), px(480.)));
    // 往上翻着看旧日志。
    assert!(!log_at_bottom(px(-200.), px(480.)));
    // 还在最顶上。
    assert!(!log_at_bottom(px(0.), px(480.)));
}

#[test]
fn memory_percent_clamps_and_handles_zero_limit() {
    assert_eq!(memory_percent(100, 0), 0.0);
    assert_eq!(memory_percent(512, 1024), 50.0);
    assert_eq!(memory_percent(2048, 1024), 100.0);
}

#[test]
fn sensitive_env_keys_are_masked_by_default() {
    assert!(is_sensitive_env_key("JWT_SIGNING_SECRET"));
    assert!(is_sensitive_env_key("postgres_password"));
    assert!(is_sensitive_env_key("INTERNAL_API_TOKEN"));
    assert!(is_sensitive_env_key("STRIPE_API_KEY"));
    assert!(is_sensitive_env_key("AWS_ACCESS_KEY_ID"));
    assert!(!is_sensitive_env_key("NODE_ENV"));
    assert!(!is_sensitive_env_key("TZ"));
    assert!(!is_sensitive_env_key("UPSTREAM_TIMEOUT"));
}

#[test]
fn filter_log_indices_matches_query_and_stderr_only() {
    let logs = vec![
        LogLine {
            stderr: false,
            text: "GET /healthz 200".into(),
        },
        LogLine {
            stderr: true,
            text: "[warn] upstream slow".into(),
        },
        LogLine {
            stderr: true,
            text: "[error] upstream timeout".into(),
        },
    ];
    assert_eq!(filter_log_indices(&logs, "", false), vec![0, 1, 2]);
    assert_eq!(filter_log_indices(&logs, "", true), vec![1, 2]);
    assert_eq!(filter_log_indices(&logs, "upstream", false), vec![1, 2]);
    assert_eq!(filter_log_indices(&logs, "timeout", true), vec![2]);
    assert!(filter_log_indices(&logs, "healthz", true).is_empty());
}

#[test]
fn split_log_timestamp_extracts_hh_mm_ss() {
    let (ts, msg) = split_log_timestamp("2026-12-07T13:40:02.123456789Z GET /healthz 200");
    assert_eq!(ts.as_deref(), Some("13:40:02"));
    assert_eq!(msg, "GET /healthz 200");

    let (ts, msg) = split_log_timestamp("plain log line without timestamp");
    assert!(ts.is_none());
    assert_eq!(msg, "plain log line without timestamp");
}

#[test]
fn capped_list_height_fits_content_until_max() {
    assert_eq!(capped_list_height(0, px(32.), px(320.)), px(0.));
    assert_eq!(capped_list_height(3, px(32.), px(320.)), px(96.));
    assert_eq!(capped_list_height(10, px(32.), px(320.)), px(320.));
    assert_eq!(capped_list_height(50, px(32.), px(320.)), px(320.));
}
