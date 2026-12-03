use super::*;

#[test]
fn port_rows_land_on_the_designed_row_centers() {
    // 设计稿里 SSH 行心 158、S3 314、VNC 418、RDP 470（822 高的画布）。
    for (kind_index, expected) in [(0, 158.), (3, 314.), (5, 418.), (6, 470.)] {
        let y = endpoint_y(kind_index, 0, 1);
        assert!(
            (y * 822. - expected).abs() < 0.001,
            "协议行 {kind_index} 的落点应落在 {expected}，实际 {}",
            y * 822.
        );
    }
}

#[test]
fn hosts_sharing_a_protocol_spread_around_the_socket() {
    // 三台 SSH 不叠成一个点：行心 158，上下各错 8px。
    let rows = [
        endpoint_y(0, 0, 3),
        endpoint_y(0, 1, 3),
        endpoint_y(0, 2, 3),
    ];
    let pixels = rows.map(|y| y * 822.);
    assert!((pixels[0] - 150.).abs() < 0.001);
    assert!((pixels[1] - 158.).abs() < 0.001);
    assert!((pixels[2] - 166.).abs() < 0.001);
}

#[test]
fn fibers_start_at_the_origin_and_end_at_the_rail() {
    for count in 1..=6 {
        for index in 0..count {
            let end_y = endpoint_y(index % 7, 0, 1);
            let curve = fiber_curve(index, count, end_y);
            assert_eq!(curve.start, (ORIGIN_X, ORIGIN_Y));
            assert_eq!(curve.end, (FIBER_END_X, end_y));
        }
    }
}

#[test]
fn the_fan_spreads_from_top_to_bottom() {
    let curve_top = fiber_curve(0, 6, 158. / 822.);
    let curve_bottom = fiber_curve(5, 6, 470. / 822.);

    // 首根先向上兜，末根先向下沉；横坐标也逐根向右展开。
    assert!(curve_top.control_a.1 < curve_top.start.1);
    assert!(curve_bottom.control_a.1 > curve_bottom.start.1);
    assert!(curve_top.control_a.0 < curve_bottom.control_a.0);
}

#[test]
fn a_single_fiber_gets_a_gentle_arc() {
    let end_y = endpoint_y(3, 0, 1);
    let curve = fiber_curve(0, 1, end_y);
    let (x0, _) = fiber_point(&curve, 0.);
    let (x1, y1) = fiber_point(&curve, 1.);
    assert!((x0 - ORIGIN_X).abs() < f32::EPSILON);
    assert!((x1 - FIBER_END_X).abs() < f32::EPSILON);
    assert!((y1 - end_y).abs() < f32::EPSILON);
    assert!(curve.control_a.1 < curve.start.1);
    assert!(curve.control_a.1 > curve.end.1);
}

#[test]
fn label_slots_stay_inside_the_canvas_and_do_not_overlap() {
    for count in 1..=6 {
        let mut points = Vec::new();
        for index in 0..count {
            let (x, y) = label_slot(index, count);
            assert!((0.0..=1.0).contains(&x), "标签 x 越界：{x}");
            assert!((0.0..=1.0).contains(&y), "标签 y 越界：{y}");
            assert!(
                !points.contains(&(x, y)),
                "{count} 台主机时第 {index} 个标签压到了别的标签"
            );
            points.push((x, y));
        }
        assert_eq!(points.len(), count);
    }
}

#[test]
fn no_hosts_means_no_labels() {
    // 空库时调用方不会画标签；这个函数仍要给出一个安全值。
    let (x, y) = label_slot(0, 0);
    assert!((0.0..=1.0).contains(&x));
    assert!((0.0..=1.0).contains(&y));
}
