# 这份 `gpui-pre-linux` 与上游的差别

`vendor/gpui-pre-linux` 逐字来自 crates.io 的 **gpui-pre-linux 0.3.12**
（Zed 的 `gpui_linux` 的快照，Apache-2.0，`LICENSE-APACHE` 与
`Cargo.toml.orig` 原样留着），`Cargo.toml` 里的 `[patch.crates-io]` 指着它。
版本号必须和 gpui-kit 钉的 `=0.3.12` 一致，patch 才会生效。

它是 `vendor/gpui-pre` 那份补丁二（**窗口隐藏**）的 Linux 一半。为什么要有
这件事、接口长什么样，见 `vendor/gpui-pre/PATCHES.md`。

## 两个后端都已支持隐藏

**X11 后端**：按 ICCCM §4.1.4（`XWithdrawWindow` 语义）撤回窗口 —— `xcb.unmap_window(x_window)` 加发往根窗口的合成 `UnmapNotify` 再 `xcb_flush`，确保即便窗口已被最小化或在重父级窗管下也能彻底退出屏幕与任务栏。`show_window` 调 `map_window` + `xcb_flush`。配合 `MapNotify` / `UnmapNotify`（`client.rs` 里已经处理），GPUI 那边的可见性会如实翻面。

**Wayland 后端**：`xdg_toplevel` 没有像 X11 那样的独立隐藏请求，但可以通过拆掉 Wayland 表面与角色对象、保留 GPUI `Window` 和 GPU 设备来实现真正的后台驻留：

- `hide_window`：先让 `WgpuRenderer::unconfigure_surface()` 释放 Vulkan/wgpu swapchain 与 `VkSurfaceKHR`（`wgpu::Device`、`Queue`、渲染管线与字形/图片图集全部保留），再按 Wayland 协议依赖顺序销毁 `kde_blur` → `background_effects` → `zxdg_toplevel_decoration_v1` → `xdg_dialog_v1` → `xdg_toplevel` → `xdg_surface` → `wp_fractional_scale_v1` → `wp_viewport` → `wl_surface` 并 flush；将 `FrameLoop` 置为 `Hidden` 停掉帧循环，并把窗口移入 `WaylandClientState.hidden_windows` 同时清理焦/悬停/按键重复与 IME 状态；状态回调延后到下一前景轮派发以避免 `App`/`Window` 重入借用冲突。
- `show_window`：新建一套干净的 `wl_surface` + `xdg_surface` + `xdg_toplevel` + `decoration` + `fractional_scale` + `viewport`（彻底规避在旧 `wl_surface` 上复用角色触发 `already has a role` / `unconfigured_buffer` 协议错误），重放保存的标题、`app_id`、最小/最大尺寸、装饰模式及最大化/全屏状态，用 `WgpuRenderer::replace_surface`（保留首次协商好的 `present_mode`，若休眠期间发生 `device_lost` 则走 `recover`）挂回新表面，注册回 `WaylandClientState.windows` 后提交无缓冲 `wl_surface.commit()`；收到合成器首个 `xdg_surface.configure` 时补设 `viewport.set_destination` 并强制渲染首帧上屏。
- `DisplayConnection::supports_window_hiding` 对 Wayland 与 X11 都返回 `true`，仅 Headless 返回 `false`。

## 逐文件改动

| 文件 | 改了什么 |
| --- | --- |
| `src/linux/x11/window.rs` | `should_close` 先释放 `callbacks` 借用再调回调；`impl PlatformWindow for X11Window` 的 `minimize` 之后加 `hide_window`（`unmap_window` + 合成 `UnmapNotify`）与 `show_window`（`map_window`），各自 `xcb_flush`。 |
| `src/linux/wayland/window.rs` | `WaylandSurfaceState` 与 `FrameLoop` 增加 `Hidden` 态；`surface` 改为 `Option<WlSurface>` 并保存恢复窗口所需元数据（标题、最小尺寸、装饰请求、`fractional_scale`）；`xdg_toplevel::Event::Close` 先释放 `callbacks` 借用；`initial_configure` 补设 `viewport.set_destination`；`impl PlatformWindow for WaylandWindow` 实现 `hide_window` 与 `show_window`。 |
| `src/linux/wayland/client.rs` | `WaylandClientState` 增加 `hidden_windows` 列表与 `hide_window`/`show_window`/`drop_hidden_window`，同步处理 `has_windows`、焦点/悬停/重复键/IME 清理以及隐藏期间的 XDG Portal 外观/按钮布局更新。 |
| `src/linux/display_connection.rs` | `impl DisplayConnection` 加 `supports_window_hiding`：X11 / Wayland 返回 `true`，Headless 返回 `false`。 |
| `src/linux/platform.rs` | `impl Platform for LinuxPlatform` 加 `supports_window_hiding`，转发给当前 `DisplayConnection`。 |

其余文件与 crates.io 上的 0.3.12 逐字节相同（`diff -r` 对照即可）。改动都带
`Local patch (see PATCHES.md)` 注释，`grep -rn "Local patch" src/` 能列全。

`display_connection.rs` 里那个 `dispatch!` 宏（按后端展开 `$connection`）在这处
用不上 —— 它把 X11 和 Wayland 绑到同一个 `$connection` 上，而这里要的正是**区分**
桌面连接与 Headless，所以写成了直接的 `match`，另两个 `#[cfg(feature = …)]` 分支保持和枚举一致。

## 测试放在哪

没有可单测的 Wayland/X11 合成器逻辑。这块按 `AGENTS.md` 的调试规则**手动验证**，
在 Wayland 与 X11 会话下分别验证：点关闭窗口（标题栏 × 或 Alt+F4）后窗口消失且
不占任务栏/概览、进程与托盘图标仍在、SSH 会话不断，从托盘点"显示主窗口"（或再
启一份单实例）窗口恢复且内容完整、再次隐藏/显示与托盘"退出"均正常。

## gpui-kit 升级 GPUI 时

见 `vendor/gpui-pre/PATCHES.md` 同名一节：换快照时四份平台 crate 一起重做，
照上表把改动重打一遍。

## 改回上游

哪天上游 GPUI 自己有了窗口隐藏的接口，把应用侧（`src/main.rs`、`src/tray/`）
换过去，然后连同 `vendor/gpui-pre`、`vendor/gpui-pre-windows`、
`vendor/gpui-pre-macos` 一起删掉，并去掉 `Cargo.toml` 里对应的四行
`[patch.crates-io]`。
