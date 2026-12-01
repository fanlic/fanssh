use super::*;
use crate::assets::Assets;
use crate::host::{AuthMethod, MonitorIntervals};
use gpui_kit::AssetSource as _;

fn sample_host(kind: HostKind, platform: &str) -> Host {
    Host {
        id: "h1".into(),
        name: "web-01".into(),
        kind,
        user: "root".into(),
        hostname: "10.0.1.11".into(),
        port: kind.default_port(),
        platform: platform.into(),
        auth_method: AuthMethod::Password,
        password: "".into(),
        key_content: "".into(),
        key_passphrase: "".into(),
        jump_host_id: None,
        monitor_intervals: MonitorIntervals::default(),
        forwards: Vec::new(),
        tags: Vec::new(),
        proxy: Default::default(),
        vnc: Default::default(),
        rdp: Default::default(),
        serial: Default::default(),
        easytier: Default::default(),
        s3: Default::default(),
        ftp: Default::default(),
        webdav: Default::default(),
        sftp: Default::default(),
        terminal_scheme: "".into(),
        shell_integration: false,
        favorites: Vec::new(),
    }
}

/// 每种协议都必须能解析到真实内嵌的 SVG 字节：路径写错或漏登 `OWNED`
/// 会在界面上画成空白方块，编译期查不出来。
#[test]
fn every_kind_protocol_icon_resolves_to_svg_bytes() {
    for kind in HostKind::ALL {
        let path = protocol_icon(kind).path();
        let bytes = Assets
            .load(&path)
            .unwrap_or_else(|error| panic!("{kind:?} 图标 {path} 读取失败：{error}"))
            .unwrap_or_else(|| panic!("{kind:?} 图标 {path} 未内嵌进应用或默认组件资源"));
        assert!(
            bytes.starts_with(b"<svg"),
            "{kind:?} 图标 {path} 不是有效 SVG"
        );
    }
}

/// 十种协议的矢量图标互不重复：一列扫下来能靠轮廓分清协议类型。
#[test]
fn protocol_icons_are_unique_across_kinds() {
    let mut seen = std::collections::HashSet::new();
    for kind in HostKind::ALL {
        let path = protocol_icon(kind).path();
        assert!(
            seen.insert(path.clone()),
            "{kind:?} 的协议图标 {path} 与其他协议重复"
        );
    }
}

/// SSH 是默认类型，第一行右缘显示发行版简称；没填平台时不占位，让长主机名拿满整行。
#[test]
fn ssh_right_meta_shows_platform_or_nothing() {
    let ubuntu = sample_host(HostKind::Ssh, "Ubuntu 24.04");
    assert_eq!(right_meta(&ubuntu), Some(RightMeta::Platform("Ubuntu".into())));

    let bare = sample_host(HostKind::Ssh, "");
    assert_eq!(right_meta(&bare), None);
}

/// 非 SSH 协议在第一行右缘显示协议微标，即便没有平台信息也能一眼和 SSH 区分。
#[test]
fn non_ssh_right_meta_always_shows_protocol_label() {
    for kind in HostKind::ALL {
        if kind == HostKind::Ssh {
            continue;
        }
        let host = sample_host(kind, "Windows");
        assert_eq!(right_meta(&host), Some(RightMeta::Protocol(kind.label())));
    }
}
