//! 欢迎页的背景织机：点阵、起点辉光，以及从提示符光口出发的光纤。
//!
//! 这一层只画"没有文字的东西"。主机名、端口排、提示符本身都是普通元素，
//! 叠在这块画布上 —— 文字要能被读屏与鼠标选中，路径交给 GPUI 的布局树
//! 反而不好办。
//!
//! 坐标全部按设计稿的 1144 × 822 归一化：原点在提示符右缘
//! `(478, 624)`，光纤落到 `x = 1000` —— 也就是端口排的左沿。每条光纤的
//! 落点由主机的协议行决定（SSH 第 1 行、S3 第 4 行、VNC 第 6 行……），
//! 同一协议的多台主机在行心上下各错开 8px，不叠成一个点。
//!
//! GPUI 没有径向渐变，辉光用几层同心圆近似；光纤的模糊同样不是滤镜，
//! 是同一根曲线用更粗、更低的透明度描三遍。整页静止时就是完整的，
//! 没有常驻动画 —— 欢迎页不该为了"活起来"占掉一帧的预算。

use gpui_kit::{
    App, Bounds, Corners, Element, GlobalElementId, Hsla, InspectorElementId, IntoElement,
    LayoutId, PathBuilder, Pixels, Point, Style, Window, fill, point, px, relative, size,
};

/// 起点（提示符右缘的小光口）在画布里的位置。
pub const ORIGIN_X: f32 = 478. / 1144.;
pub const ORIGIN_Y: f32 = 624. / 822.;

/// 光纤的终点横坐标：端口排的左沿。
pub const FIBER_END_X: f32 = 1000. / 1144.;

/// 右侧端口排的几何。欢迎面板用同一组比例把它摆到画布右侧，
/// 光纤的落点才算得准。
pub const RAIL_TOP: f32 = 96. / 822.;
pub const RAIL_HEADER: f32 = 36. / 822.;
pub const RAIL_ROW: f32 = 52. / 822.;
pub const RAIL_FOOTER: f32 = 28. / 822.;
pub const RAIL_HEIGHT: f32 = RAIL_HEADER + RAIL_ROW * 10. + RAIL_FOOTER;
pub const RAIL_RIGHT: f32 = 24. / 1144.;
pub const RAIL_WIDTH: f32 = 120. / 1144.;

/// 提示符上沿。设计稿里提示符高 48、上沿 600，中心正好落在 [`ORIGIN_Y`]。
pub const PROMPT_TOP: f32 = 600. / 822.;
pub const PROMPT_HEIGHT: Pixels = px(48.);

/// 同一协议的主机在端口行上下的错位。设计稿里三台 SSH 落在
/// 158 / 166 / 174，行心 158，各差 8px。
const PORT_JITTER: f32 = 8. / 822.;

/// 设计稿里六根光纤的标签位置（画布归一化坐标）。标签是浮在光纤旁边的
/// 注释，不追求压在线身上；这六个点已经排好疏密，少于六台时按下面的
/// 表挑一组仍然均匀的点。
const LABEL_SLOTS: [(f32, f32); 6] = [
    (560. / 1144., 372. / 822.),
    (650. / 1144., 300. / 822.),
    (742. / 1144., 258. / 822.),
    (690. / 1144., 398. / 822.),
    (724. / 1144., 496. / 822.),
    (700. / 1144., 580. / 822.),
];

/// 主机少于六台时用哪几个标签位置。按下标取，保证左右上下都散开。
const LABEL_SLOT_ORDER: [[usize; 6]; 7] = [
    [0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0],
    [1, 4, 0, 0, 0, 0],
    [1, 3, 5, 0, 0, 0],
    [0, 1, 4, 5, 0, 0],
    [0, 1, 2, 4, 5, 0],
    [0, 1, 2, 3, 4, 5],
];

/// 六根光纤的控制点纵向比例，取自设计稿。`a` 是起点到终点之间的
/// 第一个控制点，`b` 是从终点往回探的第二个控制点；按光纤序号
/// 0..=5 取样，主机少时在表上线性插值，整束仍然铺满上下。
const CONTROL_A_Y: [f32; 6] = [0.80, 0.751, 0.709, 0.497, 0.165, -0.266];
const CONTROL_B_Y: [f32; 6] = [0.047, 0.081, 0.108, 0.084, 0.180, 0.227];

/// 一条光纤的三次贝塞尔曲线，坐标是画布归一化坐标。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FiberCurve {
    pub start: (f32, f32),
    pub control_a: (f32, f32),
    pub control_b: (f32, f32),
    pub end: (f32, f32),
}

/// 第 `index` 根光纤的曲线（共 `count` 根，落点纵坐标 `end_y`）。
pub fn fiber_curve(index: usize, count: usize, end_y: f32) -> FiberCurve {
    let u = if count <= 1 {
        0.5
    } else {
        index.min(count - 1) as f32 / (count - 1) as f32
    };
    let a = sample(&CONTROL_A_Y, u);
    let b = sample(&CONTROL_B_Y, u);

    FiberCurve {
        start: (ORIGIN_X, ORIGIN_Y),
        control_a: (0.516 + 0.087 * u, ORIGIN_Y + (end_y - ORIGIN_Y) * a),
        control_b: (0.691 + 0.061 * u, end_y + (ORIGIN_Y - end_y) * b),
        end: (FIBER_END_X, end_y),
    }
}

fn sample(values: &[f32; 6], u: f32) -> f32 {
    let position = u.clamp(0., 1.) * 5.;
    let index = position.floor() as usize;
    if index >= 5 {
        values[5]
    } else {
        let fraction = position - index as f32;
        values[index] + (values[index + 1] - values[index]) * fraction
    }
}

/// 曲线在参数 `t` 处的点。测试拿它验起点与落点是否真落在设计位置上。
#[cfg(test)]
pub fn fiber_point(curve: &FiberCurve, t: f32) -> (f32, f32) {
    let t = t.clamp(0., 1.);
    let inv = 1. - t;
    let x = inv * inv * inv * curve.start.0
        + 3. * inv * inv * t * curve.control_a.0
        + 3. * inv * t * t * curve.control_b.0
        + t * t * t * curve.end.0;
    let y = inv * inv * inv * curve.start.1
        + 3. * inv * inv * t * curve.control_a.1
        + 3. * inv * t * t * curve.control_b.1
        + t * t * t * curve.end.1;
    (x, y)
}

/// 端口行的落点纵坐标（归一化）。`kind_index` 是 [`winssh_domain::HostKind::index`]，
/// `ordinal` 是同一协议里的第几台，`of_kind` 是这一协议一共几台。
pub fn endpoint_y(kind_index: usize, ordinal: usize, of_kind: usize) -> f32 {
    let center = RAIL_TOP + RAIL_HEADER + RAIL_ROW * (kind_index as f32 + 0.5);
    let offset = if of_kind > 1 {
        (ordinal as f32 - (of_kind as f32 - 1.) * 0.5) * PORT_JITTER
    } else {
        0.
    };
    (center + offset).clamp(0.01, 0.99)
}

/// 第 `index` 台主机（共 `count` 台）的标签位置。`count == 0` 返回原点。
pub fn label_slot(index: usize, count: usize) -> (f32, f32) {
    if count == 0 {
        return LABEL_SLOTS[0];
    }
    let count = count.min(6);
    let index = index.min(count - 1);
    LABEL_SLOTS[LABEL_SLOT_ORDER[count][index]]
}

/// 一根光纤的画法：颜色由它所属分组决定，落点由协议行决定。
#[derive(Clone, Copy, Debug)]
pub struct FiberSpec {
    pub color: Hsla,
    pub end_y: f32,
}

/// 画布上的结构色。纤维各自的颜色在 [`FiberSpec`] 里。
#[derive(Clone, Copy, Debug)]
pub struct LoomColors {
    pub dot: Hsla,
    pub origin: Hsla,
    pub accent: Hsla,
    /// 光纤外晕的浓度系数：暗色 0.5、浅色 0.16，取自设计稿。
    pub fiber_glow: f32,
}

/// 欢迎页背景画布。铺满父级给的矩形，不接交互。
pub struct WelcomeLoomElement {
    fibers: Vec<FiberSpec>,
    colors: LoomColors,
}

impl WelcomeLoomElement {
    pub fn new(fibers: Vec<FiberSpec>, colors: LoomColors) -> Self {
        Self { fibers, colors }
    }
}

impl Element for WelcomeLoomElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = Style {
            size: size(relative(1.).into(), relative(1.).into()),
            ..Default::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        let width = bounds.size.width;
        let height = bounds.size.height;
        if width <= px(1.) || height <= px(1.) {
            return;
        }

        let left = bounds.origin.x;
        let top = bounds.origin.y;
        let origin = point(left + width * ORIGIN_X, top + height * ORIGIN_Y);

        paint_dots(window, bounds, self.colors.dot);
        paint_origin_glow(window, origin, self.colors);
        paint_top_glow(window, left + width, top, self.colors);

        let count = self.fibers.len();
        for (index, fiber) in self.fibers.iter().enumerate() {
            let curve = fiber_curve(index, count, fiber.end_y);
            paint_fiber(window, bounds, &curve, fiber.color, self.colors.fiber_glow);
        }
    }
}

impl IntoElement for WelcomeLoomElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

fn paint_dots(window: &mut Window, bounds: Bounds<Pixels>, dot: Hsla) {
    const DOT: f32 = 1.3;

    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    let left = bounds.origin.x.as_f32();
    let top = bounds.origin.y.as_f32();

    // 横向固定四十来列。窗口再宽，点也只是变稀，不会跟着面积翻倍 ——
    // 这一层每帧都要重画，点阵不该成为大屏上的固定开销。
    let spacing = (width / 40.).max(22.);
    let fade_in = (height * 0.14).max(1.);
    let fade_out = (height * 0.12).max(1.);

    let mut y = spacing * 0.5;
    while y < height {
        let vertical = (y / fade_in)
            .min(1.)
            .min(((height - y) / fade_out).clamp(0., 1.));
        if vertical > 0.02 {
            let color = dot.opacity(vertical);
            let mut x = spacing * 0.5;
            while x < width {
                window.paint_quad(fill(
                    Bounds::new(point(px(left + x), px(top + y)), size(px(DOT), px(DOT))),
                    color,
                ));
                x += spacing;
            }
        }
        y += spacing;
    }
}

/// 起点的光晕。没有径向渐变，就用几层半透明圆叠出中心亮、边缘散开的效果。
fn paint_origin_glow(window: &mut Window, origin: Point<Pixels>, colors: LoomColors) {
    let layers = [(64., 0.030), (44., 0.050), (28., 0.075), (16., 0.110)];
    for (radius, alpha) in layers {
        paint_disc(window, origin, px(radius), colors.accent.opacity(alpha));
    }
    paint_disc(window, origin, px(9.), colors.accent.opacity(0.20));
    paint_disc(window, origin, px(4.2), colors.origin);
}

/// 右上角那一片很淡的环境光，让画布不是一块平色。
fn paint_top_glow(window: &mut Window, x: Pixels, y: Pixels, colors: LoomColors) {
    let center = point(x, y);
    for (radius, alpha) in [(520., 0.010), (360., 0.015), (240., 0.020)] {
        paint_disc(window, center, px(radius), colors.accent.opacity(alpha));
    }
}

fn paint_disc(window: &mut Window, center: Point<Pixels>, radius: Pixels, color: Hsla) {
    let bounds = Bounds::new(
        point(center.x - radius, center.y - radius),
        size(radius * 2., radius * 2.),
    );
    window.paint_quad(fill(bounds, color).corner_radii(Corners::all(radius)));
}

fn paint_fiber(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    curve: &FiberCurve,
    color: Hsla,
    glow: f32,
) {
    let to_px = |(x, y): (f32, f32)| {
        point(
            bounds.origin.x + bounds.size.width * x,
            bounds.origin.y + bounds.size.height * y,
        )
    };
    let start = to_px(curve.start);
    let control_a = to_px(curve.control_a);
    let control_b = to_px(curve.control_b);
    let end = to_px(curve.end);

    for (width, alpha) in [(12., 0.16 * glow), (5., 0.30 * glow), (1.35, 0.92)] {
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(start);
        path.cubic_bezier_to(end, control_a, control_b);
        if let Ok(path) = path.build() {
            window.paint_path(path, color.opacity(alpha));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/ui/elements/welcome_loom.rs"]
mod tests;
