use super::*;
use crate::host::{AuthMethod, MonitorIntervals};

fn host_of(name: &str, kind: HostKind) -> Host {
    Host {
        vnc: Default::default(),
        rdp: Default::default(),
        serial: Default::default(),
        easytier: Default::default(),
        s3: Default::default(),
        ftp: Default::default(),
        webdav: Default::default(),
        sftp: Default::default(),
        terminal_scheme: "".into(),
        id: name.into(),
        name: name.into(),
        kind,
        user: "root".into(),
        hostname: "10.0.0.1".into(),
        port: kind.default_port(),
        platform: "Ubuntu".into(),
        auth_method: AuthMethod::Password,
        password: "".into(),
        key_content: "".into(),
        key_passphrase: "".into(),
        jump_host_id: None,
        monitor_intervals: MonitorIntervals::default(),
        forwards: Vec::new(),
        tags: Vec::new(),
        proxy: Default::default(),
        shell_integration: false,
        favorites: Vec::new(),
    }
}

fn group(name: &str, hosts: Vec<Host>) -> HostGroup {
    HostGroup {
        name: name.into(),
        hosts,
    }
}

#[test]
fn empty_database_has_no_fibers_and_no_ports() {
    let data = WelcomeData::build(&[]);
    assert_eq!(data.total_hosts, 0);
    assert_eq!(data.total_groups, 0);
    assert!(data.strands.is_empty());
    assert!(data.groups.is_empty());
    assert_eq!(data.present_kinds(), 0);

    // 挂着空分组也一样：图例只认有主机的组。
    let data = WelcomeData::build(&[group("空", Vec::new())]);
    assert_eq!(data.total_hosts, 0);
    assert_eq!(data.total_groups, 0);
    assert!(data.groups.is_empty());
}

#[test]
fn snapshot_counts_hosts_groups_and_protocols() {
    let groups = vec![
        group(
            "生产",
            vec![
                host_of("web", HostKind::Ssh),
                host_of("db", HostKind::Ssh),
                host_of("win", HostKind::Rdp),
            ],
        ),
        group(
            "边缘",
            vec![
                host_of("tokyo", HostKind::Ssh),
                host_of("archive", HostKind::S3),
            ],
        ),
        group("实验室", vec![host_of("gpu", HostKind::Vnc)]),
        group("空", Vec::new()),
    ];
    let data = WelcomeData::build(&groups);

    assert_eq!(data.total_hosts, 6);
    assert_eq!(data.total_groups, 3);
    assert_eq!(data.present_kinds(), 4);
    assert_eq!(data.kind_counts[HostKind::Ssh.index()], 3);
    assert_eq!(data.kind_counts[HostKind::Rdp.index()], 1);
    assert_eq!(data.strands.len(), 6);
    assert_eq!(data.groups.len(), 3);
    assert_eq!(data.groups[0].count, 3);
    assert_eq!(data.groups[0].tone, 0);
    assert_eq!(data.groups[1].tone, 1);
    assert_eq!(data.groups[2].tone, 2);
    // 组内协议按 HostKind::ALL 的固定顺序排，不按建主机的先后。
    assert_eq!(
        data.groups[0].mix,
        vec![(HostKind::Ssh, 2), (HostKind::Rdp, 1)]
    );
}

#[test]
fn round_robin_takes_one_host_from_each_group_before_doubling_up() {
    let groups = vec![
        group(
            "a",
            vec![
                host_of("a1", HostKind::Ssh),
                host_of("a2", HostKind::Ssh),
                host_of("a3", HostKind::Ssh),
            ],
        ),
        group(
            "b",
            vec![host_of("b1", HostKind::Ssh), host_of("b2", HostKind::Ssh)],
        ),
        group("c", vec![host_of("c1", HostKind::Ssh)]),
    ];
    let data = WelcomeData::build(&groups);

    assert_eq!(data.strands.len(), 6);
    let names = data
        .strands
        .iter()
        .map(|strand| strand.host.name.as_ref())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["a1", "b1", "c1", "a2", "b2", "a3"]);
    // 颜色跟着分组走：三束都先亮一次，再回到第一组。
    let tones = data
        .strands
        .iter()
        .map(|strand| strand.tone)
        .collect::<Vec<_>>();
    assert_eq!(tones, vec![0, 1, 2, 0, 1, 0]);
    assert_eq!(data.hidden_hosts(), 0);
}

#[test]
fn more_than_six_hosts_are_counted_but_not_drawn() {
    let hosts = (0..8)
        .map(|index| host_of(&format!("h{index}"), HostKind::Ssh))
        .collect();
    let data = WelcomeData::build(&[group("大组", hosts)]);

    assert_eq!(data.total_hosts, 8);
    assert_eq!(data.strands.len(), 6);
    assert_eq!(data.hidden_hosts(), 2);
}

#[test]
fn only_three_group_rows_are_drawn_but_all_groups_are_counted() {
    let groups = (0..4)
        .map(|index| {
            group(
                &format!("g{index}"),
                vec![host_of(&format!("h{index}"), HostKind::Ssh)],
            )
        })
        .collect::<Vec<_>>();
    let data = WelcomeData::build(&groups);

    assert_eq!(data.total_groups, 4);
    assert_eq!(data.groups.len(), 3);
    assert_eq!(data.strands.len(), 4);
}

#[test]
fn fibers_are_sorted_by_protocol_row() {
    let groups = vec![group(
        "混排",
        vec![
            host_of("rdp", HostKind::Rdp),
            host_of("ssh", HostKind::Ssh),
            host_of("vnc", HostKind::Vnc),
        ],
    )];
    let data = WelcomeData::build(&groups);

    let kinds = data
        .strands
        .iter()
        .map(|strand| strand.host.kind)
        .collect::<Vec<_>>();
    assert_eq!(kinds, vec![HostKind::Ssh, HostKind::Vnc, HostKind::Rdp]);

    for strand in &data.strands {
        let expected = crate::ui::elements::endpoint_y(strand.host.kind.index(), 0, 1);
        assert!((strand.end_y - expected).abs() < f32::EPSILON);
    }
}

#[test]
fn digit_highlights_group_contiguous_runs() {
    let ranges = digit_highlights("6 ab 12", palette::teal())
        .into_iter()
        .map(|(range, _)| range)
        .collect::<Vec<_>>();
    assert_eq!(ranges, vec![0..1, 5..7]);

    let ranges = digit_highlights("123", palette::teal());
    assert_eq!(ranges.len(), 1);
    assert_eq!(ranges[0].0, 0..3);
}

#[test]
fn digit_highlights_ignore_text_without_numbers() {
    assert!(digit_highlights("没有数字", palette::teal()).is_empty());
}
