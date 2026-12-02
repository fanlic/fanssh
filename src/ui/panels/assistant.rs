//! 智能助手面板：右侧边栏里的一块高密度对话面板（右活动栏第五个条目）。
//!
//! 它常驻在 [`crate::ui::Workspace`] 上，由右栏借去画，开合与宽度归右栏
//! （[`crate::ui::Workspace::right_open`] / `right_resizable`），不再进 Dock。
//! 顶栏（[`Self::render_sidebar_header`]）放当前对话（点开换一段，首轮提问后
//! 由后台异步生成简短标题回写）、新开与删除、收起右栏；紧贴其下是一条 24px
//! 吸顶上下文细带（[`Self::render_context_ribbon`]），常驻展示当前绑定的会话、
//! 连接状态、命令统计或自动执行警示。
//!
//! [`Panel`] / [`BasePanel`] 的钩子（[`Panel::title`]、[`Panel::title_suffix`]、
//! [`Panel::toolbar_buttons`]）留着 —— 真把它停进 Dock 时（测试外壳就是这么做的）
//! 标题那一行改由 Dock 的标签条代画，正文就不重复画（`sidebar` 开关）。
//!
//! 消息流用开启 `measure_all` 的 [`gpui_kit::list`] 配合 [`SmoothListElement`]
//! （全量预量高 + 平滑滚轮 + 跟尾 + 回到最新）和面板持有的 `TextViewState` 缓存，
//! 避免离屏消息 0 高导致的滚动条跳动与 4KB+ 长回复滚入时二次异步解析炸高；采用高密度
//! 「运维流水线」画法：用户提问通栏浅底 + 左侧 2px 品牌蓝条（悬停右上浮出复制键）、
//! 连续的思考/命令/传输步骤以左侧细导轨与 3px 紧贴堆叠收拢成一条执行链（折叠态
//! 命令条固定 26px 单行）、助手回复通栏紧凑 Markdown + 18px 单行等宽微脚注。
//!
//! 输入行是一块紧凑卡片：多行输入框（[`Textarea`]，跟着内容长）在上，左下角是
//! 瘦身后的模式/模型/强度条，发送/停止圆键在右下角，边框、底色与聚焦光环归卡片。
//! 回车发送、Shift+回车换行 —— 见 [`AssistantPanel::render_composer`]。
//!
//! **图片跟着提问一起发。** 模型开了看图
//! （[`AssistantConfig::vision`](crate::assistant::AssistantConfig::vision)）时，
//! 在输入框里 Ctrl+V 一张图，它就排到输入框上方。图从哪儿来归用户自己（系统
//! 截图、别的截图工具、浏览器里复制的图、资源管理器里复制的图片文件），这里
//! 只认剪贴板。贴上的图先排在输入框上方（[`AssistantPanel::drafts`]），后台
//! 规整成模型收的尺寸与格式（[`ChatImage::prepare`]），按发送时随这一条提问
//! 一起走、一起落库。没开看图时 Ctrl+V 一张图只换来一句"去设置里打开"——
//! 往纯文本模型发图换来的只是一条 400。
//!
//! **命令执行模式就在输入行左下角**（[`ExecutionModeMenu`]）：手动确认 /
//! 自动执行，拨的是和设置页同一位配置。运行侧每条命令都现读它，所以审核卡片
//! 弹到一半拨过去，这一场后面的命令就照新的来。
//!
//! **命令卡片默认是收起的**：一条 `cat /etc/os-release; free -h; df -hT`
//! 的输出能有几十行，摊开来会把对话本身顶出屏幕。收着的时候留一行截断的
//! 命令（跑了什么得看得见），点一下卡片头才展开全文与输出。哪几张是开着的
//! 记在 [`AssistantPanel::expanded`]（按消息 id），换对话就清空 —— 虚拟
//! 列表按量出来的高度排版，所以开合之后那一行要重新量（[`Self::remeasure`]）。
//!
//! **模型的话是流着上屏的，一轮一轮地。** 运行侧每吐一小段就来一条
//! [`AgentEvent::TextDelta`]（思考是 [`AgentEvent::ReasoningDelta`]），
//! [`Self::stream_delta`] / [`Self::reasoning_delta`] 把它接在这一轮正在写的那条
//! 后面；这一轮说完了来一条 [`AgentEvent::TurnEnd`]（规范全文），
//! [`Self::end_turn`] 把这一轮的两条整条替换、收起、关掉，再按屏上的先后落库。
//! 所以屏上先有字、库里后有记录，和命令卡片"先落库再上屏"是反的 —— 流式输出
//! 就是这个意思。半路被停掉或者出错时，说到一半的那几条也会照样留下来。
//!
//! 一轮的界限只认 `TurnEnd`，而它**每一轮都来**、来在工具执行之前 —— 所以
//! 一场带工具的运行在屏上一定是"思考 → 工具卡片 → 思考 → 回答"。栽过：
//! 收尾原先只在正文非空白时才来，模型叫工具之前吐的那个 `"\n\n"` 开了一条
//! 却永远没关，第二轮的回答接到了它尾巴上，跑到了工具卡片前面。
//!
//! **脚注等一场跑完、落在它最后一条上。** 复制键、模型名与速度是"这条回复
//! 说完了"的记号：一场带工具的运行在屏上是好几段，中间那些片段下面不画，
//! 运行期间整场都不画，收口之后才落在最后一条上（见 [`reply_footers`]）。
//! 用户的话一发出就是完整的，复制键一直有。
//!
//! **思考默认收起，点标题再摊开看。** 推理模型开口之前那段思考自成一条消息，
//! 无论思考中还是想完后默认都只画 21px 单行标题（思考中走流光写"思考中…"，
//! 想完后换成"思考过程 · N 字"），不再自动撑开对话流；用户点击标题即可随时展开或
//! 收起灰字正文，开合和命令卡片共用 [`AssistantPanel::expanded`]，手动展开的条目
//! 不会在模型开口说话时被强行合上。
//!
//! **读终端是一问一答。** 模型调 `read_terminal`（只在用户明确要求时）时
//! 运行侧发来 [`AgentEvent::ReadTerminal`]，这里从当前会话那个面板的活动
//! 窗格读最后几行送回去（[`Self::read_terminal`]）。只读当前会话 —— 槽里
//! 空着（本机 Shell、断开的会话）就答"没有"，和命令能落到哪儿是同一个答案。
//!
//! **本机文件操作的卡片写着"本机"。** `read_file` 这四样碰的是用户自己这台
//! 电脑，结果和命令一样落成一张卡片（[`AgentEvent::Command`]），来处一格写的
//! 不是会话名而是"本机"；审核卡片上写清做什么、写什么、会不会覆盖、是不是
//! 放密钥的地方（[`render_local_proposal`]）。
//!
//! **文件传输是一张带进度条的卡片。** 模型调 `upload` / `download`（用户在对话里
//! 说了本机路径才会调）时，审核卡片上写着方向和两端路径 —— 传输**每一次**都送审，
//! 自动执行档也一样（见 [`crate::assistant::agent`]）。批准之后运行侧报来
//! [`TransferUpdate::Started`]，这里先摆一张"传输中"的卡片（不落库），进度一路
//! 更新到 [`AssistantPanel::transfers`] 里，[`TransferUpdate::Finished`] 来了再把
//! 这一行换成搬完的那张、落库。搬字节的是服务层的 [`AssistantTransfer`]（SFTP），
//! 发起运行时塞给运行侧。
//!
//! **审核卡片不进消息流**：它是一次要用户答复的暂态，固定画在输入行上方，
//! 批准或拒绝之后就消失 —— 拒绝会往消息流里落一张"已拒绝"的卡片，批准的
//! 那条则等命令跑完由执行结果卡片交代。
//!
//! **对话按主机绑定，助手只操作当前主机。** 这块面板是那格
//! [`CurrentSession`] 的看门人：中心区换了活动标签页（Dock 的 `LayoutChanged`）、
//! 那条会话连上或断了（[`SessionEvent::LivenessChanged`]）、以及每次发问之前，
//! 都重认一遍并按这台主机加载对话（[`AssistantService::conversations_for_host`]）——
//! 切到哪台就只看那台名下的对话，命令落在哪儿与看得见的对话始终同一台。
//! **运行中的那一场除外**：进行期间会话槽钉在发起那台上，切标签页不改它，
//! 这一场只跑在原主机；跑完之后下一次事件才恢复跟随。输入行上方那条会话名
//! 写的就是它 —— 断没断也写在那儿，命令会落在哪儿，用户不该靠猜。
//!
//! **文件编辑标签页也算一台机器。** 从某台主机的 SFTP 栏里打开的文件，切到
//! 那个编辑页时助手仍停在那台上 —— 编辑页带着打开它时的 [`SessionTarget`]
//! （`SftpEditorPanel::session_target`）。没有服务器
//! 标识的编辑页（FTP / S3 / WebDAV 那几档）照旧按"没有会话"处理，不会
//! 凭空绑到上一台上。
//!
//! **"当前会话"只认中心区。** 这块面板自己也停在 Dock 里，但
//! [`ActiveCenterPanel::in_center`] 只走中心区的布局树，所以它不会把自己
//! 或者右侧 dock 里的别的东西当成一条会话。
//!
//! 对话与消息的正本在库里（[`AssistantService`]），这里持有快照。
//!
//! 一次运行的分工：rig 侧（[`crate::assistant::agent`]）跑在 tokio 上，
//! 这里 spawn 一个泵把事件一条条搬回 gpui 线程。命令卡片是先落库再上屏，
//! 模型的话反过来（见上面那段）—— 两条路殊途同归：重开应用读回来的，和
//! 当时屏上看到的是同一份。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use futures::StreamExt as _;
use futures::channel::{mpsc, oneshot};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    ThemeStyled as _, WindowExt as _,
    attachment::{
        Attachment, AttachmentActions, AttachmentGroup, AttachmentMedia, AttachmentStatus,
    },
    button::{Button, ButtonVariants as _},
    dock::{BasePanel, DockArea, DockEvent, Panel, PanelEvent},
    h_flex,
    hover_card::HoverCard,
    input::{InputEvent, Textarea, TextareaState},
    menu::{DropdownMenu as _, PopupMenuItem},
    progress::Progress,
    scroll::ScrollableElement as _,
    shimmer::ShimmerText,
    spinner::Spinner,
    text::{TextView, TextViewState, TextViewStyle},
    v_flex,
};
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, Axis, ClipboardEntry, ClipboardItem, Context,
    ElementId, Entity, EventEmitter, FocusHandle, Focusable, FollowMode, Hsla,
    InteractiveElement as _, IntoElement, ListAlignment, ListState, ParentElement as _, Pixels,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task,
    WeakEntity, Window, div, img, linear_color_stop, linear_gradient, list,
    prelude::FluentBuilder as _, px, relative, rems,
};

use crate::assistant::{
    self, AgentEvent, ChatImage, ChatMessage, ChatRole, CommandStatus, Conversation,
    CurrentSession, LocalAction, LocalCommand, LocalReview, MessageBody, ModelTarget, Proposal,
    RunInput, ThinkingEffort, TransferCard, TransferDirection, TransferUpdate, Turn, TurnOutput,
    config as assistant_config, image::looks_like_image,
};
use crate::service::{AssistantService, AssistantTransfer};
use crate::sftp::human_size;
use crate::ui::elements::{SmoothListElement, SmoothScrollState, is_list_scrolled_up};
use crate::ui::menus::{
    ExecutionMode, ExecutionModeMenu, ModelGroup, ModelMenu, ThinkingEffortMenu,
};
use crate::ui::panels::{ActiveCenterPanel, SessionEvent, TerminalPanel};
use crate::ui::theme::{AppIcon, palette};
use crate::ui::views::{GUTTER, HEADER_HEIGHT, right_collapse_button};
use crate::ui::windows::{LlmConfigWindow, persist_assistant_config};
use crate::ui::Workspace;
use rust_i18n::t;

/// 标签条上那个对话名最多画多少字。按钮不会替里面的文字省略，太长会把
/// 右边那几颗动作按钮挤出标签条；20 字足以完整放下模型生成的简短标题。
const TITLE_CHARS: usize = 20;

/// 带进一场运行的历史上限（用户/助手的文字消息条数）。命令卡片不进历史，
/// 模型要旧输出的话自己再查一次，比一段过期的输出可靠。
const HISTORY_LIMIT: usize = 20;

/// 命令卡片上输出最多画多少字符。工具层已经截到 8000（喂给模型的那份），
/// 画出来还要再紧一档 —— 一张几百行的卡片会把整个对话顶出屏幕。
const OUTPUT_DISPLAY_CHARS: usize = 1_200;

/// 换对话那颗按钮在调试边界表里的名字。标签条归 Dock 画，这块面板只把一棵
/// 元素树递上去 —— 它到底有没有落到屏幕上，只有画完一帧去问这张表才知道。
const CONVERSATION_MENU_SELECTOR: &str = "assistant-conversation-menu";

/// 复制键在调试边界表里的名字。每条消息都有一颗，同名 —— 表里只会留下最后
/// 画的那一颗，所以用它的测试摆一条消息就够了。
const COPY_SELECTOR: &str = "assistant-copy";

/// 命令卡片上那块开合区（状态行 + 命令）在调试边界表里的名字。和复制键一样
/// 每张卡片一个同名的，测试摆一张卡片就够了。
const CARD_HEAD_SELECTOR: &str = "assistant-card-head";

/// 命令卡片上那块输出在调试边界表里的名字。收着的时候它压根不画 ——
/// 查不到它正是"默认收起"的证据。
const CARD_OUTPUT_SELECTOR: &str = "assistant-card-output";

/// 思考标题行在调试边界表里的名字。
const REASONING_HEAD_SELECTOR: &str = "assistant-reasoning-head";

/// 一段思考的正文在调试边界表里的名字。和命令卡片的输出一样，收着就不画。
const REASONING_BODY_SELECTOR: &str = "assistant-reasoning-body";

/// 回到最新按钮在调试边界表里的名字。
const JUMP_TO_LATEST_SELECTOR: &str = "assistant-jump-to-latest";

/// 消息列表上下预渲染区高度。配合 `ListState::measure_all()` 保证全量行高准确。
const TRANSCRIPT_OVERDRAW: Pixels = px(400.);

/// 回复脚注里那行 tokens/s 在调试边界表里的名字。
const SPEED_SELECTOR: &str = "assistant-speed";

/// 回复脚注里那个模型名在调试边界表里的名字。
const MODEL_SELECTOR: &str = "assistant-model-name";

/// 输入框空着的时候占几行。两行既摆得下一句话，也不至于在 380px 面板里喧宾夺主。
const COMPOSER_MIN_ROWS: usize = 2;

/// 输入框最多长到几行，再多就在框里滚。不封顶的话，粘一段几十行的日志进来
/// 会把整条对话顶出屏幕 —— 而那正是用户粘它进来想让助手看的东西。
const COMPOSER_MAX_ROWS: usize = 7;

/// 发送/停止那颗圆键的直径。高密度底栏按 22px 紧缩，图标按 0.75 倍跟着走。
const SEND_BUTTON_SIZE: Pixels = px(22.);

/// 停止键那颗图标按多大的按钮来算 —— 只管图标，圆本身仍是
/// [`SEND_BUTTON_SIZE`]。
///
/// 箭头是一笔细线，实心方块视觉重心大得多，小一号的图标盒才能落得匀称。
const STOP_ICON_BOX: Pixels = px(16.);

/// 写本机文件的审核卡片上，正文最多摆几行。
const WRITE_PREVIEW_LINES: usize = 8;

/// 一条提问最多贴几张图。每张图每一轮都要随整段上下文重发一遍，五张已经是
/// 七八千个 token；真要对照更多截图，分几次问比一次塞进去答得好。
const MAX_DRAFTS: usize = 5;

/// 输入行上那排缩略图的边长。紧缩到 40px，看清内容靠悬停预览。
const DRAFT_THUMB: Pixels = px(40.);

/// 消息流里缩略图的边长。定死是给虚拟列表的：行高要能量得准，图是后台解码
/// 的，解完之前和之后必须一样高。44px 让多图不再撑爆窄栏。
const MESSAGE_THUMB: Pixels = px(44.);

/// 悬停预览里那张图最长边画多大。
const PREVIEW_EDGE: f32 = 360.;

/// 输入行上缩略图那颗移除键的调试名。每张一个同名的，测试只摆一张（同复制键）。
const DRAFT_REMOVE_SELECTOR: &str = "assistant-draft-remove";

/// 一件等着用户答复的事（一条命令或一次传输）。`respond` 送回 `true`（批准）
/// 或 `false`（拒绝）；直接丢掉它（停止运行时）等于让运行收口。
struct PendingApproval {
    session: SharedString,
    proposal: Proposal,
    respond: Option<oneshot::Sender<bool>>,
}

/// 一次正在搬的传输：它那张卡片在第几行，搬到哪儿了。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LiveTransfer {
    /// 在 [`AssistantPanel::messages`] 里的下标。和 [`Streaming::index`] 一样，
    /// 运行期间没有谁删消息，所以它是稳的。
    index: usize,
    transferred: u64,
    total: u64,
}

/// 输入行上一张等着随下一条提问发出去的图。
struct Draft {
    /// 界面本地的编号：移除键与悬停预览的元素 id 靠它，规整完回来也按它认。
    id: SharedString,
    /// `None`：还在后台规整（解码、缩放、转码），画成一块转圈的占位。
    image: Option<ChatImage>,
}

/// 一张要贴上来的图从哪儿来。
enum Incoming {
    /// 已经在内存里的编码字节：剪贴板里的图、截到的图。
    Bytes(Vec<u8>),
    /// 一个图片文件：剪贴板里复制的是文件（资源管理器里 Ctrl+C 一张截图）。
    File(PathBuf),
}

/// 正在一个字一个字往外写的那条助手消息（一段话，或者一段思考）。
///
/// 原文单独留一份而不是每次从消息里读回来：`SharedString` 是不可变的，
/// 追加一段就得把整条重拼一次，攒在这儿只拼一次。
struct Streaming {
    /// 它在 [`AssistantPanel::messages`] 里的下标。运行期间没有谁会删消息
    /// （切换/新建/删除对话在跑的时候都是禁着的），所以这个下标是稳的。
    index: usize,
    text: String,
}

/// 按消息 id 持有的 Markdown 视图状态。
///
/// 不走 `TextView::markdown(id, text)` 自带的 `window.use_keyed_state`：虚拟列表把
/// 离屏消息摘掉后 GPUI 会回收 keyed state，等用户滚回那一轮时整段重新解析——
/// 超过 4KB 的长回复还会走异步解析，首帧量成 ~24px、解析落定后骤增到数百像素，
/// 直接把滚动位置顶飞；短回复反复重解析与高亮也会拖垮 120fps 流畅度。
/// 由面板集中持有后，一加载对话即全量解析，离屏不丢状态，异步解析落定时精准重测对应行。
struct CachedTextView {
    state: Entity<TextViewState>,
    /// 上一次已触发过行高重测的 `RenderedText::source()` 指纹（字节数 + FNV-1a）。
    /// 只在真正有新解析结果落定时重测，选区/悬停通知不会误触发。
    parsed_fp: (usize, u64),
    _observer: Subscription,
}

fn source_fingerprint(source: &str) -> (usize, u64) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in source.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (source.len(), hash)
}

pub struct AssistantPanel {
    service: AssistantService,
    /// Dock 的弱引用：当前是哪条会话在前面，从中心区的布局树上认。
    dock_area: WeakEntity<DockArea>,
    /// 助手唯一能操作的那台机器。运行侧握的是同一格（见模块文档）。
    session: CurrentSession,
    /// 当前那条会话所在的面板。留着它为两件事：认出"标签页真的换了"，
    /// 以及跟着它的存活变化再认一遍 —— 连上和断开都会改答案，而那两件事
    /// 不动 Dock 的布局，光听 `LayoutChanged` 听不见。
    current: Option<Entity<TerminalPanel>>,
    _liveness: Option<Subscription>,
    _layout: Option<Subscription>,
    conversations: Vec<Conversation>,
    /// 当前这段对话所属的主机 id（= 最近一次空闲跟随时的活动主机）。
    /// 切换主机标签页时助手只加载这台主机名下的对话；`None` 是活动标签页
    /// 不是可绑定的远端会话（没开终端、本机 Shell、或已断开的会话）。
    host_of: Option<SharedString>,
    /// 当前对话。`None` = 空白的新对话，发第一条时才建档。
    active: Option<SharedString>,
    /// 这段对话用的模型（[`crate::assistant::ModelConfig::id`]）与思考强度，
    /// 输入行上那两颗键画的就是它们。按对话各记各的（见
    /// [`Conversation::model_id`]）；空白新对话从配置里的默认起步
    /// （[`Self::adopt_defaults`]）。记着的模型删了也不改这一格 —— 画和发都按
    /// [`crate::assistant::AssistantConfig::resolve_model`] 现退。
    model_id: SharedString,
    effort: Option<ThinkingEffort>,
    /// 正在跑的那一场用的模型名。每一轮收尾时记到回复上（脚注里那一格）——
    /// 跑到一半换了模型，这一场的回复仍是发起时那个模型说的。
    run_model: SharedString,
    messages: Vec<ChatMessage>,
    /// 手动摊开着的那几条命令卡片或思考块（按消息 id）。默认一律收起。
    expanded: HashSet<SharedString>,
    /// 开启 `measure_all` 的消息列表状态，消除离屏 0 高导致的滚动跳动。
    list_state: ListState,
    /// 离散鼠标滚轮的平滑滚动动画状态。
    smooth_scroll: SmoothScrollState,
    /// 按消息 id 缓存的 Markdown 视图状态，避免离屏回收后滚入重解析与跳高。
    text_views: HashMap<SharedString, CachedTextView>,
    composer: Entity<TextareaState>,
    /// 输入行上等着随下一条提问发出去的图，按贴进来的先后。换对话不清空 ——
    /// 和输入框里打了一半的字一样，是用户还没发出去的东西。
    drafts: Vec<Draft>,
    /// 一场运行正在进行。进行中不许发第二条、不许切换或删除对话。
    running: bool,
    /// 这一轮正在流式写入的正文，没有就是这一轮还没开口（或者已经收尾了）。
    streaming: Option<Streaming>,
    /// 这一轮正在流式写入的思考。和 `streaming` 一样只活到这一轮收尾
    /// （[`Self::end_turn`]）；开口说话之后它还在，只是已经收起来了。
    reasoning: Option<Streaming>,
    pending: Option<PendingApproval>,
    /// 正在搬的那几次传输，按运行侧给的传输编号。
    transfers: HashMap<u64, LiveTransfer>,
    /// "停止"按钮。置位后运行在下一个模型/工具边界收口。
    cancel: Arc<AtomicBool>,
    /// 当前 tokio 任务的中止句柄，用来立刻打断模型网络等待。
    run_abort: Option<tokio::task::AbortHandle>,
    /// 事件泵。面板没了它跟着没，运行侧发现通道关了自己收口。
    _run: Option<Task<()>>,
    _composer_subscription: gpui_kit::Subscription,
    /// 是否停在右侧边栏里（而不是 Dock 里）。在右栏时没有标签条代画标题，
    /// 正文自己顶上那一行标题（对话切换 / 新开 / 删除 / 收起）；在 Dock 里时
    /// 那一行不画 —— 否则对话菜单会和标签条上那颗重名重画。
    sidebar: bool,
}

/// Dock 要面板会报 [`PanelEvent`]（关闭、缩放这类），这块面板自己不报
/// 任何一条 —— 它既不关自己也不缩放，那些都归 Dock 的标签条。
impl EventEmitter<PanelEvent> for AssistantPanel {}

impl Focusable for AssistantPanel {
    /// 交出去的是输入框的句柄：Dock 把这块面板叫到前面时，光标就该在
    /// 能打字的地方。
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.read(cx).focus_handle(cx)
    }
}

impl AssistantPanel {
    pub fn new(
        service: AssistantService,
        dock_area: WeakEntity<DockArea>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(service, dock_area, window, cx);
        this.refresh_session(window, cx);
        this
    }

    /// 测试用：不去碰库的一具空壳，快照由测试自己摆。
    #[cfg(test)]
    fn from_snapshot(
        service: AssistantService,
        dock_area: WeakEntity<DockArea>,
        messages: Vec<ChatMessage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(service, dock_area, window, cx);
        this.refresh_session(window, cx);
        this.set_messages(messages, cx);
        this
    }

    fn build(
        service: AssistantService,
        dock_area: WeakEntity<DockArea>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list_state = ListState::new(0, ListAlignment::Top, TRANSCRIPT_OVERDRAW).measure_all();
        list_state.set_follow_mode(FollowMode::Tail);
        let weak_panel = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, cx| {
            let weak_panel = weak_panel.clone();
            cx.defer(move |cx| {
                let _ = weak_panel.update(cx, |_, cx| cx.notify());
            });
        });
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(t!("assistant.composer"))
                // 回车发送、Shift+回车换行：聊天框的通行约定。换行得留着 ——
                // 一段贴进来的报错或者配置不该在输入框里被拍平成一行。
                .submit_on_enter(true)
                .auto_grow(COMPOSER_MIN_ROWS, COMPOSER_MAX_ROWS)
        });
        let _composer_subscription = cx.subscribe_in(
            &composer,
            window,
            |this, _, event: &InputEvent, window, cx| {
                // Shift+回车换的那一行也报一条 PressEnter（`shift: true`），
                // 不挑一下的话每换一行就发一次。
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.send(window, cx);
                }
            },
        );

        // 中心区一动就重认当前会话。`LayoutChanged` 比"切了标签页"宽 ——
        // 拖拽、分屏、开关标签页都会来一下 —— 但重认一遍只是走一趟布局树，
        // 而漏掉任何一种都会让助手停在上一台机器上。
        let _layout = dock_area.upgrade().map(|area| {
            cx.subscribe_in(&area, window, |this, _, event: &DockEvent, window, cx| {
                if matches!(event, DockEvent::LayoutChanged) {
                    this.refresh_session(window, cx);
                }
            })
        });

        let config = assistant_config::global();
        Self {
            service,
            dock_area,
            session: CurrentSession::default(),
            current: None,
            _liveness: None,
            _layout,
            conversations: Vec::new(),
            host_of: None,
            active: None,
            model_id: config.default_model.into(),
            effort: config.default_effort,
            run_model: SharedString::default(),
            messages: Vec::new(),
            expanded: HashSet::new(),
            list_state,
            smooth_scroll: SmoothScrollState::new(),
            text_views: HashMap::new(),
            composer,
            drafts: Vec::new(),
            running: false,
            streaming: None,
            reasoning: None,
            pending: None,
            transfers: HashMap::new(),
            cancel: Arc::new(AtomicBool::new(false)),
            run_abort: None,
            _run: None,
            _composer_subscription,
            sidebar: false,
        }
    }

    /// 工作区把助手停进右侧边栏时喊一声：此后正文自己画标题行。
    pub(crate) fn set_sidebar_mode(&mut self, on: bool) {
        self.sidebar = on;
    }

    /// 按当前绑定的主机（[`Self::host_of`]）重读对话列表，并把最近一段的消息
    /// 读回来。主机为空（没开可绑定的会话）就是清空。
    ///
    /// 读不出来只记日志 —— 面板照常可用，从一段空白对话开始。
    fn reload_conversations(&mut self, cx: &mut Context<Self>) {
        let Some(host_id) = self.host_of.clone() else {
            self.conversations.clear();
            self.active = None;
            self.adopt_defaults();
            self.set_messages(Vec::new(), cx);
            return;
        };
        // 先清掉上一台主机残下的快照，等库的这一拍里不会串到别的主机上。
        self.active = None;
        self.adopt_defaults();
        self.set_messages(Vec::new(), cx);
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let conversations = match service.conversations_for_host(&host_id).await {
                Ok(conversations) => conversations,
                Err(error) => {
                    log::warn!("助手对话列表读不出来：{error:#}");
                    return;
                }
            };
            let latest = conversations.first().map(|chat| chat.id.clone());
            let messages = match &latest {
                Some(id) => service.messages(id).await.unwrap_or_default(),
                None => Vec::new(),
            };
            _ = this.update(cx, |this, cx| {
                // 等库的这一拍里用户又切到别的主机就别覆盖。
                if this.host_of.as_ref() == Some(&host_id) {
                    this.conversations = conversations;
                    if let Some(id) = &latest {
                        this.adopt_conversation(id);
                    }
                    this.active = latest;
                    this.set_messages(messages, cx);
                }
            });
        })
        .detach();
    }

    // ─── 当前会话 ───────────────────────────────────────────────────────────

    /// 重认一遍"助手眼下能操作的是哪台机器"，并按这台主机加载对话。
    ///
    /// 三处叫它：中心区布局一动（换标签页正是其中一种）、当前那条会话的存活
    /// 翻面、以及每次发问之前。认的是 [`ActiveCenterPanel::in_center`] ——
    /// 终端会话与"从某台主机打开的文件编辑页"都算一条绑着机器的标签页，
    /// 与侧边栏发命令片段认的是同一棵布局树上的活动标签（那边只要终端，
    /// 见 [`TerminalPanel::active_in`]）。
    ///
    /// **对话跟着主机走，但运行中的那一场不跟。** 空闲时切到哪台就加载那台的
    /// 对话；一场运行进行期间，[`Self::host_of`] 与会话槽钉在发起那台上，切标签
    /// 页不把会话槽改到别的机器（运行握的还是这一格，见 [`Self::session`]），
    /// 只随这条会话自己的重连/断开刷新。跑完之后下一次事件再恢复跟随。
    fn refresh_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 运行中：绑定主机就是发起那一场时活动的面板（存活订阅挂在它身上）。
        // 只刷它自己的存活，不跟活动标签页切机器。
        if self.running {
            if let Some(current) = self.current.clone() {
                let target = current.read(cx).session_target(cx);
                let before = self.session.get().map(|target| target.id);
                let after = target.as_ref().map(|target| target.id.clone());
                self.session.set(target);
                if before != after {
                    cx.notify();
                }
            }
            return;
        }

        // 中心区当前那个标签页：终端会话，或者一份从某台主机打开的远端文件。
        // 编辑页也绑着一台机器 —— 它是从哪台的 SFTP 栏里打开的，就还是哪一台。
        let active = self
            .dock_area
            .upgrade()
            .and_then(|area| ActiveCenterPanel::in_center(&area, window, cx));

        // 存活订阅只挂在终端上：编辑页不会自己报"断了"，它的目标在
        // [`ActiveCenterPanel::session_target`] 里按句柄的开关现判。
        let panel = match &active {
            Some(ActiveCenterPanel::Terminal(panel)) => Some(panel.clone()),
            Some(ActiveCenterPanel::Container(host_tab)) => host_tab.upgrade(),
            _ => None,
        };

        // 真的换了面板才重挂存活订阅：同一个面板反复重挂只是把上一条丢掉
        // 再建一条，白费。
        if self.current.as_ref().map(Entity::entity_id) != panel.as_ref().map(Entity::entity_id) {
            self._liveness = panel.as_ref().map(|panel| {
                cx.subscribe_in(
                    panel,
                    window,
                    |this, _, event: &SessionEvent, window, cx| {
                        if event == &SessionEvent::LivenessChanged {
                            this.refresh_session(window, cx);
                        }
                    },
                )
            });
            self.current = panel.clone();
        }

        let target = active.and_then(|active| active.session_target(cx));
        let active_host = target.as_ref().map(|target| target.id.clone());
        let before = self.session.get().map(|target| target.id);
        let after = active_host.clone();
        self.session.set(target);

        // 活动主机换了（含从有到无、从无到有）：切到这台主机的对话列表。
        if self.host_of != active_host {
            self.host_of = active_host;
            self.reload_conversations(cx);
        }
        // 布局事件比"当前会话变了"频繁得多（拖一次分隔条就是一串），
        // 答案没变就别让面板跟着重画。
        if before != after {
            self.sync_composer_placeholder(window, cx);
            cx.notify();
        }
    }

    /// 按当前会话与运行状态同步输入框占位文案，让用户视线落在底栏时仍清楚
    /// 这一句会落到哪台机器上。
    fn sync_composer_placeholder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder: SharedString = if self.running {
            t!("assistant.composer_running").into()
        } else if let Some(target) = self.session.get() {
            t!("assistant.composer_on_host", host => target.name).into()
        } else if self.host_of.is_some() {
            t!("assistant.composer_disconnected").into()
        } else {
            t!("assistant.composer").into()
        };
        self.composer
            .update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
    }

    /// 点击空态里的快捷排障条目：填入输入框并把光标放进去，用户可补充细节或直接回车发送。
    fn fill_starter(
        &mut self,
        prompt: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt, window, cx);
        });
        let handle = self.composer.focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    // ─── 消息快照 ───────────────────────────────────────────────────────────

    fn set_messages(&mut self, messages: Vec<ChatMessage>, cx: &mut Context<Self>) {
        let count = messages.len();
        self.messages = messages;
        // 换了一批消息，上一批摊开的那几张与 Markdown 缓存一起作废；新读进来的
        // 这批一律收着，并立即启动全部 Markdown 解析，避免滚到长回复时二次异步炸高。
        self.expanded.clear();
        self.text_views.clear();
        self.smooth_scroll.cancel();
        for idx in 0..count {
            if self.messages[idx].role == ChatRole::Assistant
                && let MessageBody::Text { text, .. } = &self.messages[idx].body
                && !text.is_empty()
            {
                let id = self.messages[idx].id.clone();
                let text = text.clone();
                self.ensure_text_view(&id, &text, cx);
            }
        }
        self.list_state.reset(count);
        self.list_state.set_follow_mode(FollowMode::Tail);
        cx.notify();
    }

    /// 为指定消息建好并监听持久化的 `TextViewState`。
    fn ensure_text_view(
        &mut self,
        id: &SharedString,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Entity<TextViewState> {
        if let Some(entry) = self.text_views.get(id) {
            return entry.state.clone();
        }
        let state = cx.new(|cx| TextViewState::markdown(text, cx));
        let parsed_fp = source_fingerprint(state.read(cx).rendered_text().source());
        let msg_id = id.clone();
        let observer = cx.observe(&state, move |this, tv, cx| {
            this.on_text_view_changed(&msg_id, &tv, cx);
        });
        self.text_views.insert(
            id.clone(),
            CachedTextView {
                state: state.clone(),
                parsed_fp,
                _observer: observer,
            },
        );
        state
    }

    /// `TextViewState` 的后台解析（4KB+ 长回复或流式增量）真正落定时触发对应行重测。
    /// 选区、悬停等不改变已解析源码的通知直接忽略，避免无谓重排。
    fn on_text_view_changed(
        &mut self,
        id: &SharedString,
        tv: &Entity<TextViewState>,
        cx: &mut Context<Self>,
    ) {
        let fp = source_fingerprint(tv.read(cx).rendered_text().source());
        let Some(entry) = self.text_views.get_mut(id) else {
            return;
        };
        if entry.parsed_fp == fp {
            return;
        }
        entry.parsed_fp = fp;
        if let Some(index) = self.messages.iter().position(|message| &message.id == id) {
            self.remeasure(index, cx);
        }
    }

    /// 点了第 `index` 张命令卡片或思考块的头：开合翻个面。
    ///
    /// 翻完要重新量这一行 —— 虚拟列表按量出来的高度排版，不量的话摊开的
    /// 内容会被切在旧高度里。
    fn toggle_card(&mut self, id: &SharedString, index: usize, cx: &mut Context<Self>) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.clone());
        }
        self.remeasure(index, cx);
    }

    fn push_message(&mut self, message: ChatMessage, cx: &mut Context<Self>) {
        let index = self.messages.len();
        if message.role == ChatRole::Assistant
            && let MessageBody::Text { text, .. } = &message.body
            && !text.is_empty()
        {
            self.ensure_text_view(&message.id, text, cx);
        }
        self.messages.push(message);
        self.list_state.splice(index..index, 1);
        // 上一行卸掉末尾 pb_4、新行需要立刻量出真实高度（即使当前停在上方未跟尾）。
        let start = index.saturating_sub(1);
        self.list_state.remeasure_items(start..index + 1);
        if self.list_state.is_following_tail() {
            self.smooth_scroll.cancel();
        }
        cx.notify();
    }

    /// 滚回对话最底端并恢复跟尾。
    fn scroll_to_end(&mut self, cx: &mut Context<Self>) {
        self.smooth_scroll.cancel();
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        cx.notify();
    }

    /// 界面本地的消息 id。落库那份由服务层分配，这份只喂给元素 id ——
    /// 重开应用读回来的是库里那份，两边不必对上。
    fn local_id() -> SharedString {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        format!("local-{}", COUNTER.fetch_add(1, Ordering::Relaxed)).into()
    }

    // ─── 流式输出 ───────────────────────────────────────────────────────────

    /// 模型又吐出一小段字：接到这一轮正在写的那条后面，还没开口就先开一条。
    ///
    /// 只有空白的那几段不开新的一条：模型常在叫工具之前先吐一个 `"\n\n"`，
    /// 为它开一条只会在对话里留一块空白。
    fn stream_delta(&mut self, delta: &str, cx: &mut Context<Self>) {
        let Some(streaming) = self.streaming.as_mut() else {
            if delta.trim().is_empty() {
                return;
            }
            self.push_message(
                ChatMessage {
                    id: Self::local_id(),
                    role: ChatRole::Assistant,
                    body: MessageBody::text(delta.to_owned()),
                },
                cx,
            );
            self.streaming = Some(Streaming {
                index: self.messages.len() - 1,
                text: delta.to_owned(),
            });
            return;
        };

        streaming.text.push_str(delta);
        let index = streaming.index;
        let text = SharedString::from(streaming.text.as_str());
        let Some(message) = self.messages.get_mut(index) else {
            return;
        };
        let id = message.id.clone();
        message.body = MessageBody::text(text.clone());
        if let Some(entry) = self.text_views.get(&id) {
            let tv = entry.state.clone();
            tv.update(cx, |state, cx| state.push_str(delta, cx));
        } else {
            self.ensure_text_view(&id, &text, cx);
            self.remeasure(index, cx);
        }
        cx.notify();
    }

    /// 思考又来了一小段：接到这一轮正在写的那段后面，还没想过就先开一条。
    ///
    /// 默认保持收起（不加入 `expanded`），流式期间标题走流光写"思考中…"；
    /// 仅在用户主动点开时才展开灰字正文并随增量重测行高。
    fn reasoning_delta(&mut self, delta: &str, cx: &mut Context<Self>) {
        let Some(reasoning) = self.reasoning.as_mut() else {
            if delta.trim().is_empty() {
                return;
            }
            let id = Self::local_id();
            self.push_message(
                ChatMessage {
                    id,
                    role: ChatRole::Assistant,
                    body: MessageBody::Reasoning {
                        text: delta.to_owned().into(),
                    },
                },
                cx,
            );
            self.reasoning = Some(Streaming {
                index: self.messages.len() - 1,
                text: delta.to_owned(),
            });
            return;
        };

        reasoning.text.push_str(delta);
        let index = reasoning.index;
        let text = SharedString::from(reasoning.text.as_str());
        let Some(message) = self.messages.get_mut(index) else {
            return;
        };
        let is_open = self.expanded.contains(&message.id);
        message.body = MessageBody::Reasoning { text };
        if is_open {
            self.remeasure(index, cx);
        } else {
            cx.notify();
        }
    }

    /// 这一轮说完了：思考与正文都换成规范全文、关掉这一轮。返回要落库的那几条，
    /// 按屏上的先后。
    ///
    /// `output` 是运行侧报的规范内容（[`AgentEvent::TurnEnd`]）；`None` 是没等到
    /// 它（用户按了停、中途出错），那就按流出来的样子留下。
    ///
    /// 不管这一轮流出过什么，走完这里两个槽都是空的 —— 下一轮的字一定另起
    /// 一条，排在这一轮的工具卡片后面（见模块文档里栽过的那一次）。规范全文
    /// 说这一轮其实没有正文、屏上却开了一条的（被重试作废的增量），那条撤掉。
    fn end_turn(&mut self, output: Option<TurnOutput>, cx: &mut Context<Self>) -> Vec<MessageBody> {
        let mut finished = Vec::new();

        let canonical = output
            .as_ref()
            .map(|output| output.reasoning.clone())
            .filter(|text| !text.trim().is_empty());
        match self.reasoning.take() {
            Some(slot) => {
                let body = MessageBody::Reasoning {
                    text: canonical.unwrap_or(slot.text).into(),
                };
                let mut is_open = false;
                if let Some(message) = self.messages.get_mut(slot.index) {
                    message.body = body.clone();
                    is_open = self.expanded.contains(&message.id);
                }
                if is_open {
                    self.remeasure(slot.index, cx);
                } else {
                    cx.notify();
                }
                finished.push(body);
            }
            // 思考没流出来、规范内容里却有（不流思考的供应商）：补一条收着的。
            None => {
                if let Some(text) = canonical {
                    let body = MessageBody::Reasoning { text: text.into() };
                    self.push_message(
                        ChatMessage {
                            id: Self::local_id(),
                            role: ChatRole::Assistant,
                            body: body.clone(),
                        },
                        cx,
                    );
                    finished.push(body);
                }
            }
        }

        let slot = self.streaming.take();
        let body = match output {
            Some(output) => (!output.text.trim().is_empty())
                .then(|| MessageBody::reply(output.text, output.tokens_per_sec)),
            None => slot
                .as_ref()
                .filter(|slot| !slot.text.trim().is_empty())
                .map(|slot| MessageBody::text(slot.text.clone())),
        }
        // 脚注里写着是哪个模型答的。名字是空的（测试里没走过发送的那种）就不记。
        .map(|body| match self.run_model.is_empty() {
            true => body,
            false => body.with_model(self.run_model.clone()),
        });
        match (slot, body) {
            (Some(slot), Some(body)) => {
                let mut updated = None;
                if let Some(message) = self.messages.get_mut(slot.index) {
                    message.body = body.clone();
                    if let MessageBody::Text { text, .. } = &message.body
                        && !text.is_empty()
                    {
                        updated = Some((message.id.clone(), text.clone()));
                    }
                }
                if let Some((id, text)) = updated {
                    if let Some(entry) = self.text_views.get(&id) {
                        let tv = entry.state.clone();
                        tv.update(cx, |state, cx| state.set_text(&text, cx));
                    } else {
                        self.ensure_text_view(&id, &text, cx);
                    }
                }
                self.remeasure(slot.index, cx);
                finished.push(body);
            }
            (Some(slot), None) => self.remove_message(slot.index, cx),
            (None, Some(body)) => {
                self.push_message(
                    ChatMessage {
                        id: Self::local_id(),
                        role: ChatRole::Assistant,
                        body: body.clone(),
                    },
                    cx,
                );
                finished.push(body);
            }
            (None, None) => {}
        }
        finished
    }

    /// 撤掉第 `index` 行。
    fn remove_message(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.messages.len() {
            return;
        }
        let removed = self.messages.remove(index);
        self.expanded.remove(&removed.id);
        self.text_views.remove(&removed.id);
        self.list_state.splice(index..index + 1, 0);
        let new_len = self.messages.len();
        if new_len > 0 {
            let lo = index.saturating_sub(1).min(new_len - 1);
            let hi = (index + 1).min(new_len);
            self.list_state.remeasure_items(lo..hi);
        }
        cx.notify();
    }

    /// 第 `index` 行的内容变了，让虚拟列表重新量它。
    ///
    /// 不量的话它还按旧高度排，一边流一边长的那条会被切掉尾巴 ——
    /// 而那恰好是用户正盯着的一行。
    fn remeasure(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.messages.len() {
            self.list_state.remeasure_items(index..index + 1);
        }
        cx.notify();
    }

    // ─── 文件传输 ───────────────────────────────────────────────────────────

    /// 运行侧报来一次传输的进展。开始：摆一张"传输中"的卡片；进度：记下；
    /// 结束：把那一行换成搬完的卡片，交出去落库。
    fn transfer_update(
        &mut self,
        update: TransferUpdate,
        cx: &mut Context<Self>,
    ) -> Option<MessageBody> {
        match update {
            TransferUpdate::Started { id, card } => {
                let index = self.messages.len();
                self.transfers.insert(
                    id,
                    LiveTransfer {
                        index,
                        ..Default::default()
                    },
                );
                self.push_message(
                    ChatMessage {
                        id: Self::local_id(),
                        role: ChatRole::Assistant,
                        body: MessageBody::Transfer(card),
                    },
                    cx,
                );
                None
            }
            TransferUpdate::Progress {
                id,
                transferred,
                total,
            } => {
                if let Some(live) = self.transfers.get_mut(&id) {
                    live.transferred = transferred;
                    live.total = total;
                    cx.notify();
                }
                None
            }
            TransferUpdate::Finished { id, card } => {
                let live = self.transfers.remove(&id)?;
                let body = MessageBody::Transfer(card);
                let message = self.messages.get_mut(live.index)?;
                message.body = body.clone();
                // 进度条换成了一行数目或者一句原因，行高变了。
                self.remeasure(live.index, cx);
                Some(body)
            }
        }
    }

    /// 运行收尾时还挂着的传输：运行侧没报结束就没了（不该发生，但运行可能
    /// 中途崩掉）。屏上那张别一直写着"传输中"，记成失败；不落库 —— 它到底
    /// 搬没搬完，这边说不准。
    fn abandon_transfers(&mut self, cx: &mut Context<Self>) {
        for (_, live) in self.transfers.drain() {
            if let Some(MessageBody::Transfer(card)) = self
                .messages
                .get_mut(live.index)
                .map(|message| &mut message.body)
            {
                card.status = CommandStatus::Failed;
            }
        }
        cx.notify();
    }

    // ─── 多会话管理 ─────────────────────────────────────────────────────────

    /// 新开一段空白对话。真正的建档等第一条提问 —— 一段没说过话的对话
    /// 不值得占一行库。
    fn new_conversation(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.active = None;
        self.adopt_defaults();
        self.set_messages(Vec::new(), cx);
    }

    /// 切到另一段对话，消息从库里现读；输入行上那两颗键换成它记着的模型与强度。
    fn open_conversation(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.running || self.active.as_ref() == Some(&id) {
            return;
        }
        self.adopt_conversation(&id);
        self.active = Some(id.clone());
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let messages = service.messages(&id).await.unwrap_or_default();
            _ = this.update(cx, |this, cx| {
                // 等库的这一拍里用户又切走了就别覆盖。
                if this.active.as_ref() == Some(&id) {
                    this.set_messages(messages, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// 删掉当前对话，回到空白。
    fn delete_conversation(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(id) = self.active.take() else {
            return;
        };
        self.conversations.retain(|chat| chat.id != id);
        self.adopt_defaults();
        self.set_messages(Vec::new(), cx);
        let service = self.service.clone();
        cx.spawn(async move |_, _| {
            if let Err(error) = service.delete_conversation(&id).await {
                log::warn!("助手对话删不掉：{error:#}");
            }
        })
        .detach();
    }

    /// 把后台生成的简短标题回填到内存快照里并重画标题栏。
    fn apply_conversation_title(
        &mut self,
        id: &SharedString,
        title: SharedString,
        cx: &mut Context<Self>,
    ) {
        if let Some(chat) = self.conversations.iter_mut().find(|chat| &chat.id == id) {
            chat.title = title;
            cx.notify();
        }
    }

    /// 类似 Claude Code：在后台为新对话并发归纳一个简短标题，写库后静默更新标题栏。
    ///
    /// 独立于主运行任务（`detach`）：用户中途停止或继续发问都不影响它，失败/超时
    /// 或对话已被删时安静保留建档时的默认标题。
    fn start_title_generation(
        &self,
        id: SharedString,
        target: ModelTarget,
        excerpt: String,
        cx: &mut Context<Self>,
    ) {
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let title = match crate::db::run(assistant::generate_title(target, excerpt)).await {
                Ok(Some(title)) => title,
                Ok(None) => return,
                Err(error) => {
                    log::debug!("自动生成对话标题失败（保留默认标题）：{error:#}");
                    return;
                }
            };
            if let Err(error) = service.rename_conversation(&id, &title).await {
                log::debug!("对话自动标题回写跳过：{error:#}");
                return;
            }
            _ = this.update(cx, |this, cx| {
                this.apply_conversation_title(&id, title.into(), cx);
            });
        })
        .detach();
    }

    // ─── 模型与思考强度 ─────────────────────────────────────────────────────

    /// 空白新对话的起点：配置里记着的默认（输入框里最近一次挑的那个）。
    fn adopt_defaults(&mut self) {
        let config = assistant_config::global();
        self.model_id = config.default_model.into();
        self.effort = config.default_effort;
    }

    /// 照一段对话记着的模型与强度摆好输入行上那两颗键；没记过（升级前的旧
    /// 对话）就用默认。
    fn adopt_conversation(&mut self, id: &SharedString) {
        match self.conversations.iter().find(|chat| &chat.id == id) {
            Some(chat) if !chat.model_id.is_empty() => {
                self.model_id = chat.model_id.clone();
                self.effort = chat.effort;
            }
            _ => self.adopt_defaults(),
        }
    }

    /// 输入行上换了模型：思考强度按新模型认的档位退一档（见
    /// [`crate::assistant::thinking::fallback`]），然后照 [`Self::choose`] 记下。
    fn choose_model(&mut self, model_id: SharedString, cx: &mut Context<Self>) {
        let config = assistant_config::global();
        let effort = match config.find_model(&model_id) {
            Some((_, model)) => model.effort(self.effort).or(self.effort),
            None => self.effort,
        };
        self.choose(model_id, effort, cx);
    }

    /// 输入行上换了模型或思考强度：记到这段对话上（还没建档的空白对话等第一
    /// 条提问建档时一起记），并写回配置当新对话的起点 —— 下一段新对话接着用
    /// 用户最近挑的那个。
    ///
    /// 运行中也能换：这一场的模型在发起时已经定格，换的是下一条。
    fn choose(
        &mut self,
        model_id: SharedString,
        effort: Option<ThinkingEffort>,
        cx: &mut Context<Self>,
    ) {
        self.model_id = model_id.clone();
        self.effort = effort;

        let mut config = assistant_config::global();
        if config.default_model != model_id.as_ref() || config.default_effort != effort {
            config.default_model = model_id.to_string();
            config.default_effort = effort;
            persist_assistant_config(config, cx);
        }

        if let Some(id) = self.active.clone() {
            if let Some(chat) = self.conversations.iter_mut().find(|chat| chat.id == id) {
                chat.model_id = model_id.clone();
                chat.effort = effort;
            }
            // 只管写、不等结果回界面：直接扔到数据层 runtime 上，不占一个界面
            // 任务 —— 界面上那一格已经换好了，库里那一行晚一拍落下也无妨。
            let service = self.service.clone();
            crate::db::runtime().spawn(async move {
                if let Err(error) = service.set_conversation_model(&id, &model_id, effort).await {
                    log::warn!("对话的模型存不下去：{error:#}");
                }
            });
        }
        cx.notify();
    }

    // ─── 贴图 ───────────────────────────────────────────────────────────────

    /// 往输入行上贴几张图。规整在后台做：先占一块转圈的位子，规整完换成
    /// 缩略图，规整不了的撤掉并说一声。
    ///
    /// 模型没开看图就一张都不收，只说一声去设置里打开。超出 [`MAX_DRAFTS`]
    /// 的那几张不收，也说一声。
    fn attach(&mut self, incoming: Vec<Incoming>, window: &mut Window, cx: &mut Context<Self>) {
        if incoming.is_empty() {
            return;
        }
        let vision = assistant_config::global()
            .target(&self.model_id, self.effort)
            .is_some_and(|target| target.vision);
        if !vision {
            window.push_notification(t!("assistant.vision_off"), cx);
            return;
        }
        let room = MAX_DRAFTS.saturating_sub(self.drafts.len());
        if incoming.len() > room {
            window.push_notification(t!("assistant.too_many_images", count => MAX_DRAFTS), cx);
        }

        for source in incoming.into_iter().take(room) {
            let id = Self::local_id();
            self.drafts.push(Draft {
                id: id.clone(),
                image: None,
            });
            // 一张 4K 截图解码、缩放、再编码要上百毫秒，不能在 gpui 线程上做。
            let prepare = cx.background_spawn(async move {
                match source {
                    Incoming::Bytes(bytes) => ChatImage::prepare(&bytes),
                    Incoming::File(path) => ChatImage::open(&path),
                }
            });
            cx.spawn_in(window, async move |this, cx| {
                let result = prepare.await;
                _ = this.update_in(cx, |this, window, cx| {
                    this.prepared(&id, result, window, cx);
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// 后台规整完一张。这期间用户可能已经把它移除了，那就什么都不做。
    fn prepared(
        &mut self,
        id: &SharedString,
        result: anyhow::Result<ChatImage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.drafts.iter().position(|draft| &draft.id == id) else {
            return;
        };
        match result {
            Ok(image) => self.drafts[index].image = Some(image),
            Err(error) => {
                self.drafts.remove(index);
                window.push_notification(
                    t!("assistant.image_failed", error => format!("{error:#}")),
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn remove_draft(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.drafts.retain(|draft| &draft.id != id);
        cx.notify();
    }

    /// 输入框里按了粘贴（Ctrl+V / 右键菜单）：剪贴板里是图就接过来，
    /// 返回 `true` 让输入框别再插字。
    ///
    /// **剪贴板里有字就按字贴。** 从 Excel、Word、网页复制出来的东西常常字和
    /// 一张渲染图一起带着，这时候用户要的是字；截图工具放进剪贴板的只有图。
    fn paste_into_composer(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let has_text = item.entries().iter().any(
            |entry| matches!(entry, ClipboardEntry::String(string) if !string.text.is_empty()),
        );
        if has_text {
            return false;
        }
        let images = clipboard_images(item);
        if images.is_empty() {
            return false;
        }
        self.attach(images, window, cx);
        true
    }

    // ─── 读终端与执行模式 ───────────────────────────────────────────────────

    /// 模型要读的那几行：当前会话那个面板活动窗格上最后 `lines` 行。
    ///
    /// 槽里空着就不读，哪怕中心区停着一个本机 Shell —— 助手够得着的只有当前
    /// 那条会话，命令落不到的地方，屏上的字也不该被它拿走。
    fn read_terminal(&self, lines: usize, cx: &App) -> Option<String> {
        self.session.get()?;
        self.current.as_ref()?.read(cx).recent_output(lines, cx)
    }

    /// 输入行左下角那颗模式键选了一档：写回配置（缓存当场换、落库在后台），
    /// 重画这扇窗 —— 标签条上的警示牌和模式键都跟着它。
    ///
    /// 不管有没有在跑：运行侧每条命令现读这一位，拨过去就是为了让这一场
    /// 后面的命令照新的来。面板自己不记这一位（画的时候现读配置），所以
    /// 这里用不着 `self`。
    fn set_execution_mode(mode: ExecutionMode, window: &mut Window, cx: &mut App) {
        let mut config = assistant_config::global();
        if config.auto_execute == mode.is_auto() {
            return;
        }
        config.auto_execute = mode.is_auto();
        persist_assistant_config(config, cx);
        // 那个函数重画不了发起调用的这扇窗（窗口此刻被借走了），这里补上。
        window.refresh();
    }

    // ─── 发送与运行 ─────────────────────────────────────────────────────────

    /// 发出去：输入框里的字连同输入行上的图。只贴了图、一个字没写也能发。
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let prompt = self.composer.read(cx).value().trim().to_string();
        if prompt.is_empty() && self.drafts.is_empty() {
            return;
        }
        // 这一场连哪个模型在这一刻定格：记着的那个删了就按规矩退（见
        // [`crate::assistant::AssistantConfig::resolve_model`]），对话记下的是
        // 实际用上的那一个。
        let config = assistant_config::global();
        let Some(((_, model), target)) = config
            .resolve_model(&self.model_id)
            .zip(config.target(&self.model_id, self.effort))
            .filter(|(_, target)| target.ready())
        else {
            window.push_notification(t!("assistant.not_configured"), cx);
            return;
        };
        let model_id = SharedString::from(model.id.clone());
        let effort = target.effort;
        let title_target = config.title_target(&model_id);
        if !self.drafts.is_empty() {
            // 图贴上之后又换了不看图的模型（或者去设置里关了看图）：不替用户做主
            // 把图扔掉 —— 是移除这几张图，还是换个能看图的模型，由用户自己挑。
            if !target.vision {
                window.push_notification(t!("assistant.vision_off"), cx);
                return;
            }
            if self.drafts.iter().any(|draft| draft.image.is_none()) {
                window.push_notification(t!("assistant.image_preparing"), cx);
                return;
            }
        }
        let images: Vec<ChatImage> = self
            .drafts
            .drain(..)
            .filter_map(|draft| draft.image)
            .collect();
        self.composer
            .update(cx, |input, cx| input.set_value("", window, cx));

        // 发问之前再认一次。两条事件（布局、存活）之间难免有缝，而这一趟
        // 只是走一遍布局树 —— 用户按下发送的那一刻，"助手站在哪台机器上"
        // 不该有第二种答案。
        self.refresh_session(window, cx);

        // 绑定的主机会话断了（host_of 有值但够不着机器）：这一条发不出去 ——
        // 让模型给出一串打不到任何机器的命令不如先说清楚。够不着机器但仍可操作
        // 本机的无主机态（host_of 为空）不在这里拦。
        if self.host_of.is_some() && self.session.get().is_none() {
            window.push_notification(t!("assistant.host_disconnected"), cx);
            return;
        }

        // 对话历史在这一刻定格；当前会话不定格，它跟着标签页走。
        let turns: Vec<Turn> = self
            .messages
            .iter()
            .filter_map(|message| match &message.body {
                MessageBody::Text { text, images, .. } => Some(Turn {
                    role: message.role,
                    text: text.to_string(),
                    images: images.clone(),
                }),
                // 思考只给人看（见 [`MessageBody::Reasoning`]），命令与传输
                // 卡片见 [`HISTORY_LIMIT`]。
                MessageBody::Reasoning { .. }
                | MessageBody::Command { .. }
                | MessageBody::Transfer { .. } => None,
            })
            .collect();
        let start = turns.len().saturating_sub(HISTORY_LIMIT);
        let history = turns[start..].to_vec();

        let body = MessageBody::Text {
            text: prompt.clone().into(),
            images: images.clone(),
            tokens_per_sec: None,
            model: None,
        };
        self.push_message(
            ChatMessage {
                id: Self::local_id(),
                role: ChatRole::User,
                body: body.clone(),
            },
            cx,
        );

        self.running = true;
        self.sync_composer_placeholder(window, cx);
        self.run_model = target.model.clone().into();
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let session = self.session.clone();
        let service = self.service.clone();
        let active = self.active.clone();
        // 这段对话落库时绑定的主机；无活动会话的无主机态落空串。
        let host_id = self.host_of.clone().unwrap_or_default();
        let (events_tx, mut events_rx) = mpsc::unbounded();

        self._run = Some(cx.spawn_in(window, async move |this, cx| {
            // 第一条提问才建档。建不出来（库坏了）就只跑不存，界面照常。
            let mut title_after_reply = false;
            let conversation = match active {
                Some(id) => Some(id),
                None => match service
                    .create_conversation(&prompt, &host_id, &model_id, effort)
                    .await
                {
                    Ok(chat) => {
                        let id = chat.id.clone();
                        let prompt_for_title = prompt.clone();
                        let title_target_now =
                            (!prompt_for_title.trim().is_empty()).then(|| title_target.clone()).flatten();
                        title_after_reply = prompt_for_title.trim().is_empty();
                        _ = this.update(cx, |this, cx| {
                            this.conversations.insert(0, chat);
                            this.active = Some(id.clone());
                            // 类似 Claude Code：有文字提问时立刻并发归纳简短标题，
                            // 不阻塞主对话；只贴图没写字则等首轮答复出来再归纳。
                            if let Some(target) = title_target_now {
                                this.start_title_generation(id.clone(), target, prompt_for_title, cx);
                            }
                            cx.notify();
                        });
                        Some(id)
                    }
                    Err(error) => {
                        log::warn!("助手对话建不了档，这一场只跑不存：{error:#}");
                        None
                    }
                },
            };
            if let Some(id) = &conversation
                && let Err(error) = service.append_message(id, ChatRole::User, body).await
            {
                log::warn!("用户消息存不下去：{error:#}");
            }

            // rig 在 tokio 上跑（reqwest 要它的 reactor），这里只当泵。
            //
            // 命令卡片仍是先落库再上屏；模型的话不能这么办 —— 流式输出的
            // 意思就是先上屏，等这一轮说完了（`TurnEnd`）再把规范全文落库。
            let run = crate::db::runtime().spawn(assistant::run(RunInput {
                target,
                session,
                history,
                prompt,
                images,
                events: events_tx,
                cancel,
                transfer: Arc::new(AssistantTransfer),
            }));
            let abort = run.abort_handle();
            if this
                .update(cx, |this, _| this.run_abort = Some(abort))
                .is_err()
            {
                run.abort();
                return;
            }

            // 一轮收尾交出来的那几条，按屏上的先后落库。
            let save = async |finished: Vec<MessageBody>| {
                let Some(id) = &conversation else {
                    return;
                };
                for body in finished {
                    if let Err(error) = service.append_message(id, ChatRole::Assistant, body).await
                    {
                        log::warn!("助手消息存不下去：{error:#}");
                    }
                }
            };

            while let Some(event) = events_rx.next().await {
                let (role, body) = match event {
                    // 一小段思考：接到正在写的那段后面，不落库。
                    AgentEvent::ReasoningDelta(delta) => {
                        let alive = this.update(cx, |this, cx| this.reasoning_delta(&delta, cx));
                        if alive.is_err() {
                            return;
                        }
                        continue;
                    }
                    // 一小段字：接到正在写的那条消息尾巴上，不落库。
                    AgentEvent::TextDelta(delta) => {
                        let alive = this.update(cx, |this, cx| this.stream_delta(&delta, cx));
                        if alive.is_err() {
                            return;
                        }
                        continue;
                    }
                    // 这一轮说完了：屏上那两条换成规范全文、收起来，然后落库。
                    AgentEvent::TurnEnd(output) => {
                        let title_excerpt = (title_after_reply && !output.text.trim().is_empty())
                            .then(|| output.text.clone());
                        let Ok(finished) =
                            this.update(cx, |this, cx| {
                                if let (Some(id), Some(target), Some(excerpt)) = (
                                    conversation.clone(),
                                    title_target.clone(),
                                    title_excerpt,
                                ) {
                                    title_after_reply = false;
                                    this.start_title_generation(id, target, excerpt, cx);
                                }
                                this.end_turn(Some(output), cx)
                            })
                        else {
                            return;
                        };
                        save(finished).await;
                        continue;
                    }
                    AgentEvent::Command {
                        session,
                        command,
                        output,
                        ok,
                    } => (
                        ChatRole::Assistant,
                        MessageBody::Command {
                            command: command.into(),
                            session,
                            output: output.into(),
                            status: if ok {
                                CommandStatus::Ok
                            } else {
                                CommandStatus::Failed
                            },
                        },
                    ),
                    // 一次传输的进展：开始和进度只上屏，结束那张落库。
                    AgentEvent::Transfer(update) => {
                        let Ok(finished) = this.update(cx, |this, cx| this.transfer_update(update, cx))
                        else {
                            return;
                        };
                        if let Some(body) = finished {
                            save(vec![body]).await;
                        }
                        continue;
                    }
                    AgentEvent::Approval(request) => {
                        let alive = this.update(cx, |this, cx| {
                            this.pending = Some(PendingApproval {
                                session: request.session,
                                proposal: request.proposal,
                                respond: Some(request.respond),
                            });
                            cx.notify();
                        });
                        if alive.is_err() {
                            return;
                        }
                        continue;
                    }
                    // 模型要读终端：现读现答，不落库（读走了什么由运行侧随后
                    // 发来的那张卡片交代）。
                    AgentEvent::ReadTerminal(request) => {
                        let output =
                            this.read_with(cx, |this, cx| this.read_terminal(request.lines, cx));
                        let Ok(output) = output else {
                            return;
                        };
                        _ = request.respond.send(output);
                        continue;
                    }
                };
                if let Some(id) = &conversation
                    && let Err(error) = service.append_message(id, role, body.clone()).await
                {
                    log::warn!("助手消息存不下去：{error:#}");
                }
                let alive = this.update(cx, |this, cx| {
                    this.push_message(
                        ChatMessage {
                            id: Self::local_id(),
                            role,
                            body,
                        },
                        cx,
                    );
                });
                if alive.is_err() {
                    return;
                }
            }

            // 这一轮没等到收尾（用户按了停，或者中途出错）：想到一半、说到
            // 一半的那几条按流出来的样子留下 —— 屏上已经写着它们了，重开应用
            // 该还在。
            let leftover = this
                .update(cx, |this, cx| this.end_turn(None, cx))
                .unwrap_or_default();
            save(leftover).await;

            // 通道关了 = 运行收尾。错误摆进消息流而不是弹通知：它是这段
            // 对话的一部分，用户切回来还该看得见出了什么事。
            let failure = match run.await {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(format!("{error:#}")),
                Err(join_error) if join_error.is_cancelled() => None,
                Err(join_error) => Some(join_error.to_string()),
            };
            _ = this.update_in(cx, |this, window, cx| {
                this.running = false;
                this.run_abort = None;
                // 收口之后脚注才落到这一场的最后一条上（见 [`reply_footers`]），
                // 那一行的高度跟着变了 —— 不重新量，新长出来的脚注会被切在旧
                // 高度里。
                this.remeasure(this.messages.len().saturating_sub(1), cx);
                this.pending = None;
                this.abandon_transfers(cx);
                if let Some(reason) = failure {
                    this.push_message(
                        ChatMessage {
                            id: Self::local_id(),
                            role: ChatRole::Assistant,
                            body: MessageBody::text(t!("assistant.run_failed", error => reason)),
                        },
                        cx,
                    );
                }
                // 这一场跑完了，恢复"跟随活动标签页"：这期间用户若切到了别的
                // 主机，此刻就把对话换成那台的。
                this.refresh_session(window, cx);
                this.sync_composer_placeholder(window, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 停止这一场：立刻中止当前任务，原子标志留给模型/工具边界兜底。
    fn stop(&mut self, cx: &mut Context<Self>) {
        if !self.running {
            return;
        }
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(abort) = self.run_abort.take() {
            abort.abort();
        }
        self.pending = None;
        cx.notify();
    }

    /// 审核：批准（`true`）或拒绝（`false`）。拒绝往消息流里落一张卡片 ——
    /// 批准的那条等命令跑完（传输搬完）由结果卡片交代，这里不重复记。
    fn decide(&mut self, approve: bool, cx: &mut Context<Self>) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        if let Some(respond) = pending.respond.take() {
            _ = respond.send(approve);
        }
        if !approve {
            let body = match pending.proposal {
                Proposal::Command(command) => MessageBody::Command {
                    command: command.into(),
                    session: pending.session,
                    output: SharedString::default(),
                    status: CommandStatus::Denied,
                },
                Proposal::Transfer(request) => MessageBody::Transfer(TransferCard::planned(
                    pending.session,
                    &request,
                    CommandStatus::Denied,
                )),
                // 本机文件操作被拒绝也落一张命令卡片，来处写的是"本机"。
                Proposal::Local(review) => MessageBody::Command {
                    command: review.action.describe().into(),
                    session: pending.session,
                    output: SharedString::default(),
                    status: CommandStatus::Denied,
                },
                // 本机命令被拒绝同样落一张卡片，命令原文就是那一行。
                Proposal::LocalShell(command) => MessageBody::Command {
                    command: command.describe().into(),
                    session: pending.session,
                    output: SharedString::default(),
                    status: CommandStatus::Denied,
                },
            };
            if let Some(id) = self.active.clone() {
                let service = self.service.clone();
                let record = body.clone();
                cx.spawn(async move |_, _| {
                    if let Err(error) = service
                        .append_message(&id, ChatRole::Assistant, record)
                        .await
                    {
                        log::warn!("拒绝记录存不下去：{error:#}");
                    }
                })
                .detach();
            }
            self.push_message(
                ChatMessage {
                    id: Self::local_id(),
                    role: ChatRole::Assistant,
                    body,
                },
                cx,
            );
        }
        cx.notify();
    }

    // ─── 渲染 ───────────────────────────────────────────────────────────────

    /// 当前对话的标题，截到标签条放得下的长度。
    fn conversation_title(&self) -> SharedString {
        self.active
            .as_ref()
            .and_then(|id| self.conversations.iter().find(|chat| &chat.id == id))
            .map(|chat| {
                if chat.title.chars().count() > TITLE_CHARS {
                    let mut clipped: String = chat.title.chars().take(TITLE_CHARS).collect();
                    clipped.push('…');
                    clipped.into()
                } else {
                    chat.title.clone()
                }
            })
            .unwrap_or_else(|| t!("assistant.new_chat").into())
    }

    /// 标题即菜单：点开列出全部对话，挑一段切过去。
    fn render_conversation_menu(
        &self,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let conversations = self.conversations.clone();
        let active = self.active.clone();
        let this = cx.entity().downgrade();

        Button::new("assistant-conversations")
            .ghost()
            .xsmall()
            .label(title)
            .icon(IconName::ChevronDown)
            .disabled(self.running)
            // 这颗按钮画没画出来，是"还换得了对话吗"唯一问得到的地方 ——
            // 标签条是 Dock 画的，这边只递了一棵元素树上去。非测试档是空操作。
            .debug_selector(|| CONVERSATION_MENU_SELECTOR.to_string())
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let mut menu = menu.min_w(px(240.));
                if conversations.is_empty() {
                    return menu.item(PopupMenuItem::element({
                        move |_, cx| {
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(t!("assistant.no_chats"))
                                .into_any_element()
                        }
                    }));
                }
                for chat in conversations.iter() {
                    let id = chat.id.clone();
                    let label = chat.title.clone();
                    let selected = active.as_ref() == Some(&chat.id);
                    let this = this.clone();
                    let mut item = PopupMenuItem::element(move |_, _| {
                        div()
                            .w_full()
                            .truncate()
                            .child(label.clone())
                            .into_any_element()
                    })
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        _ = this.update(cx, |this, cx| this.open_conversation(id, cx));
                    });
                    if selected {
                        item = item.icon(Icon::new(IconName::Check).with_size(px(14.)));
                    }
                    menu = menu.item(item);
                }
                menu
            })
    }

    /// 吸顶上下文细带（24px）：取代底部"当前会话："条，紧贴顶栏下方。
    ///
    /// 左侧用已有品红点交代连接态 + 主机名 + 登录地址（极窄时先截地址）；右侧按模式
    /// 与状态切换「命令/传输计数」「已就绪」「执行中锁标」「会话已断开」「⚡ 自动执行」。
    fn render_context_ribbon(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.get();
        let connected = session.is_some();
        let disconnected = self.host_of.is_some() && !connected;
        let auto_execute = assistant_config::global().auto_execute;
        let (cmds, xfers) = count_run_stats(&self.messages);

        let (bg, border_color) = if disconnected {
            (
                palette::coral().opacity(0.08),
                palette::coral().opacity(0.30),
            )
        } else if auto_execute && !self.running {
            (
                palette::amber().opacity(0.07),
                palette::amber().opacity(0.26),
            )
        } else {
            (palette::surface(cx), cx.theme().sidebar_border)
        };

        let dot_color = if self.running {
            palette::teal()
        } else if disconnected {
            palette::coral()
        } else if connected {
            palette::magenta()
        } else {
            palette::idle(cx)
        };

        let host_label: SharedString = match &session {
            Some(target) => target.name.clone(),
            None if disconnected => self.host_of.clone().unwrap_or_default(),
            None => t!("assistant.no_session").into(),
        };
        let secondary: Option<SharedString> = if self.running {
            Some(t!("assistant.session_locked_hint").into())
        } else {
            session
                .as_ref()
                .filter(|target| !target.login.is_empty())
                .map(|target| target.login.clone())
        };

        h_flex()
            .flex_shrink_0()
            .h(px(24.))
            .px(px(9.))
            .gap_1p5()
            .items_center()
            .bg(bg)
            .border_b_1()
            .border_color(border_color)
            .child(div().size(px(6.)).flex_shrink_0().rounded_full().bg(dot_color))
            .child(
                div()
                    .flex_shrink_0()
                    .max_w(px(120.))
                    .truncate()
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(match connected || self.running {
                        true => cx.theme().foreground,
                        false => cx.theme().muted_foreground,
                    })
                    .child(host_label),
            )
            .when_some(secondary, |this, text| {
                this.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(10.))
                        .text_color(palette::idle(cx))
                        .child(text),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .child(if self.running {
                        render_ribbon_pill(
                            None,
                            t!("assistant.session_running"),
                            palette::teal(),
                        )
                        .into_any_element()
                    } else if disconnected {
                        render_ribbon_pill(
                            None,
                            t!("assistant.session_disconnected_short"),
                            palette::coral(),
                        )
                        .into_any_element()
                    } else if auto_execute {
                        render_ribbon_pill(
                            Some(AppIcon::Zap),
                            t!("assistant.auto_run_badge"),
                            palette::amber(),
                        )
                        .into_any_element()
                    } else if !connected {
                        render_ribbon_pill(
                            None,
                            t!("assistant.session_local_only"),
                            palette::sky(),
                        )
                        .into_any_element()
                    } else if cmds > 0 || xfers > 0 {
                        let summary = format_run_stats(cmds, xfers);
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.))
                            .text_color(palette::idle(cx))
                            .child(summary)
                            .into_any_element()
                    } else {
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.))
                            .text_color(palette::idle(cx))
                            .child(t!("assistant.session_ready"))
                            .into_any_element()
                    }),
            )
    }

    /// 消息流；一条消息都没有时画底锚定的运维起手面板（[`Self::render_empty_state`]）。
    fn render_transcript(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.messages.is_empty() && !self.running {
            return self.render_empty_state(cx);
        }

        let messages = Rc::new(self.messages.clone());
        let expanded = Rc::new(self.expanded.clone());
        let text_views: Rc<HashMap<SharedString, Entity<TextViewState>>> = Rc::new(
            self.text_views
                .iter()
                .map(|(id, entry)| (id.clone(), entry.state.clone()))
                .collect(),
        );
        // 当前绑定会话的显示名：与它同台的命令步骤行不必每行重复印主机名，
        // 只有"本机"或跨主机的历史记录才挂作用域徽标。
        let bound_session = self.session.get().map(|target| target.name);
        // 正在搬的那几张卡片按行号认，行渲染器只拿得到行号。
        let live: Rc<HashMap<usize, LiveTransfer>> = Rc::new(
            self.transfers
                .values()
                .map(|live| (live.index, *live))
                .collect(),
        );
        // 正在想的那一条：标题写"思考中"，别的都写"思考过程"。开口说话之后
        // 槽还在（等这一轮收尾），但已经不算在想了。
        let thinking = self
            .reasoning
            .as_ref()
            .filter(|_| self.streaming.is_none())
            .map(|reasoning| reasoning.index);
        // 脚注（复制键、模型名、速度）画在哪几行：跑完那一场的最后一条回复
        // （见 [`reply_footers`]）。
        let footer = Rc::new(reply_footers(&self.messages, self.running));
        let this = cx.entity().downgrade();
        let scrolled_up = is_list_scrolled_up(&self.list_state);
        let fade_color = cx.theme().background;
        let tokens = cx.theme().semantic_tokens();

        let list_el = list(self.list_state.clone(), move |index, _, cx| {
            let Some(message) = messages.get(index) else {
                return div().into_any_element();
            };
            let prev = index.checked_sub(1).and_then(|i| messages.get(i));
            let disclosure = Disclosure {
                open: expanded.contains(&message.id),
                toggle: {
                    let this = this.clone();
                    let id = message.id.clone();
                    Rc::new(move |cx: &mut App| {
                        _ = this.update(cx, |this, cx| this.toggle_card(&id, index, cx));
                    })
                },
            };
            let element = render_message(
                message,
                disclosure,
                thinking == Some(index),
                footer.contains(&index),
                live.get(&index),
                bound_session.as_ref(),
                text_views.get(&message.id),
                cx,
            );
            // 方案 A 高密度节奏：步骤条（思考 / 命令 / 传输）用左侧 1px 细轨与
            // 3px 紧贴堆叠收拢成一条执行链；新用户提问隔 12px 标出轮次边界。
            // 首条步骤用 mt(5) 留出干净间隔再起导轨，后续同链步骤用 pt(3) 让导轨连贯不断。
            let is_step = is_step_body(&message.body);
            let prev_is_step = prev.is_some_and(|m| is_step_body(&m.body));
            let wrapped = if is_step {
                div()
                    .w_full()
                    .min_w_0()
                    .when(prev.is_some() && !prev_is_step, |this| this.mt(px(5.)))
                    .when(prev_is_step, |this| this.pt(px(3.)))
                    .pl(px(8.))
                    .border_l_1()
                    .border_color(cx.theme().border)
                    .child(element)
            } else {
                let top_gap = match (prev, message.role) {
                    (None, _) => px(0.),
                    (Some(_), ChatRole::User) => px(12.),
                    (Some(_), ChatRole::Assistant) => px(6.),
                };
                div().w_full().min_w_0().pt(top_gap).child(element)
            };
            // 行内带上左右 9px 边距、末行带 pb_4 底部留白：列表自身不设 padding，
            // 保证滚动条量程、到端判断与实际内容高度口径完全一致。
            div()
                .w_full()
                .min_w_0()
                .px(px(9.))
                .when(index + 1 == messages.len(), |this| this.pb_4())
                .child(wrapped)
                .into_any_element()
        })
        .size_full()
        .min_h_0();

        let smooth_list = SmoothListElement::new(
            "assistant-transcript-smooth",
            self.list_state.clone(),
            self.smooth_scroll.clone(),
            list_el,
        );

        div()
            .id("assistant-transcript")
            .relative()
            .size_full()
            .min_h_0()
            .pt_2()
            .overflow_hidden()
            .child(
                div()
                    .id("assistant-transcript-viewport")
                    .relative()
                    .size_full()
                    .min_h_0()
                    .min_w_0()
                    .child(smooth_list)
                    .when(scrolled_up, |this| {
                        this.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(rems(3.))
                                .bg(linear_gradient(
                                    180.,
                                    linear_color_stop(fade_color.opacity(0.), 0.),
                                    linear_color_stop(fade_color, 1.),
                                )),
                        )
                    })
                    .vertical_scrollbar(&self.list_state),
            )
            .when(scrolled_up, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(rems(1.))
                        .flex()
                        .justify_center()
                        .child(
                            Button::new("assistant-jump-to-latest")
                                .secondary()
                                .icon(IconName::ArrowDown)
                                .tooltip(t!("assistant.jump_to_latest"))
                                .rounded(cx.theme().radius_full())
                                .border_1()
                                .border_color(tokens.colors.border)
                                .bg(tokens.colors.background)
                                .text_color(tokens.colors.foreground)
                                .debug_selector(|| JUMP_TO_LATEST_SELECTOR.to_string())
                                .on_click(cx.listener(|this, _, _, cx| this.scroll_to_end(cx))),
                        ),
                )
            })
            .into_any_element()
    }

    /// 空态：底锚定的高密度运维起手面板，取代原先居中的长段说明书。
    fn render_empty_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let connected = self.session.get().is_some();
        let cap_card = |icon: AppIcon, tone: Hsla, title: SharedString, desc: SharedString| {
            div()
                .flex_1()
                .min_w_0()
                .px_2()
                .py_1p5()
                .rounded(px(6.))
                .bg(palette::surface(cx))
                .border_1()
                .border_color(cx.theme().border.opacity(0.65))
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(Icon::new(icon).with_size(px(11.)).flex_shrink_0().text_color(tone))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.))
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(title),
                        ),
                )
                .child(
                    div()
                        .mt_0p5()
                        .text_size(px(10.))
                        .line_height(relative(1.35))
                        .text_color(palette::idle(cx))
                        .child(desc),
                )
        };

        let starters: [(&str, AppIcon, SharedString, SharedString); 3] = [
            (
                "starter-terminal",
                AppIcon::Terminal,
                t!("assistant.starter_terminal").into(),
                t!("assistant.starter_terminal_tag").into(),
            ),
            (
                "starter-resources",
                AppIcon::Activity,
                t!("assistant.starter_resources").into(),
                t!("assistant.starter_resources_tag").into(),
            ),
            (
                "starter-services",
                AppIcon::Server,
                t!("assistant.starter_services").into(),
                t!("assistant.starter_services_tag").into(),
            ),
        ];

        v_flex()
            .size_full()
            .justify_end()
            .px(px(10.))
            .pb_2p5()
            .gap_2p5()
            .child(
                div()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .child(
                                Icon::new(AppIcon::Sparkles)
                                    .with_size(px(15.))
                                    .text_color(palette::teal()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(t!("assistant.empty_title")),
                            ),
                    )
                    .child(
                        div()
                            .mt_0p5()
                            .text_size(px(11.5))
                            .line_height(relative(1.48))
                            .text_color(cx.theme().muted_foreground)
                            .child(match connected {
                                true => t!("assistant.empty_bound_hint"),
                                false => t!("assistant.empty_unbound_hint"),
                            }),
                    ),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .items_stretch()
                    .child(cap_card(
                        AppIcon::Terminal,
                        palette::teal(),
                        t!("assistant.cap_remote_title").into(),
                        t!("assistant.cap_remote_desc").into(),
                    ))
                    .child(cap_card(
                        AppIcon::Laptop,
                        palette::sky(),
                        t!("assistant.cap_local_title").into(),
                        t!("assistant.cap_local_desc").into(),
                    ))
                    .child(cap_card(
                        AppIcon::Upload,
                        palette::magenta(),
                        t!("assistant.cap_sftp_title").into(),
                        t!("assistant.cap_sftp_desc").into(),
                    )),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .pl_0p5()
                            .text_size(px(10.5))
                            .font_medium()
                            .text_color(palette::idle(cx))
                            .child(t!("assistant.starters_label")),
                    )
                    .children(starters.into_iter().map(|(id, icon, prompt, tag)| {
                        let fill = prompt.clone();
                        h_flex()
                            .id(id)
                            .h(px(28.))
                            .px_2()
                            .gap_1p5()
                            .items_center()
                            .rounded(px(5.))
                            .bg(palette::surface(cx))
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.65))
                            .hover(|this| {
                                this.bg(palette::surface_strong(cx))
                                    .border_color(cx.theme().border)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.fill_starter(fill.clone(), window, cx);
                            }))
                            .child(
                                Icon::new(icon)
                                    .with_size(px(12.))
                                    .flex_shrink_0()
                                    .text_color(palette::teal()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(cx.theme().foreground)
                                    .child(prompt),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(9.5))
                                    .text_color(palette::idle(cx))
                                    .child(tag),
                            )
                    })),
            )
            .child(
                div()
                    .px_2()
                    .py_1p5()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.6))
                    .text_size(px(10.5))
                    .line_height(relative(1.45))
                    .text_color(palette::idle(cx))
                    .child(t!("assistant.empty_policy")),
            )
            .into_any_element()
    }

    /// 绑定会话已断开时的就地提醒，紧贴输入卡上方，避免用户打完一段字才弹错。
    fn render_disconnected_notice(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .mx_2()
            .mb_1p5()
            .px_2()
            .py_1p5()
            .rounded(px(5.))
            .bg(palette::coral().opacity(0.08))
            .border_1()
            .border_color(palette::coral().opacity(0.35))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .text_size(px(11.))
                    .font_semibold()
                    .text_color(palette::coral())
                    .child(Icon::new(IconName::TriangleAlert).with_size(px(12.)))
                    .child(t!("assistant.disconnected_banner_title")),
            )
            .child(
                div()
                    .mt_0p5()
                    .text_size(px(10.5))
                    .line_height(relative(1.4))
                    .text_color(cx.theme().muted_foreground)
                    .child(t!("assistant.disconnected_banner_hint")),
            )
    }

    /// 审核卡片：固定在输入行上方的紧凑警示条。风险标签（覆盖 / 敏感凭据）前置到
    /// 标题右端，不用往下滚才看到高危提醒。
    fn render_approval(
        &self,
        pending: &PendingApproval,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let session = pending.session.clone();
        let mut risks: Vec<SharedString> = Vec::new();
        let mut note: Option<SharedString> = None;
        let mut approve_label: SharedString = t!("assistant.approve").into();

        let (kind_title, target_label, body): (SharedString, SharedString, AnyElement) =
            match &pending.proposal {
                Proposal::Command(command) => (
                    t!("assistant.approval_cmd_short").into(),
                    SharedString::from(format!("@{session}")),
                    div()
                        .w_full()
                        .px_2()
                        .py_1p5()
                        .rounded(px(4.))
                        .bg(palette::recessed(cx))
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(10.5))
                        .line_height(relative(1.42))
                        .child(command.clone())
                        .into_any_element(),
                ),
                Proposal::Transfer(request) => {
                    if request.overwrite {
                        risks.push(t!("assistant.risk_overwrite").into());
                    }
                    note = Some(t!("assistant.approval_transfer_note").into());
                    approve_label = t!("assistant.approve_transfer").into();
                    (
                        match request.direction {
                            TransferDirection::Upload => t!("assistant.approval_upload_short"),
                            TransferDirection::Download => t!("assistant.approval_download_short"),
                            // 助手的两个工具只搬本机与当前会话之间，审查卡片不会有这两档。
                            TransferDirection::RemoteCopy | TransferDirection::RemoteMove => {
                                unreachable!("助手不搬远端到远端的复制 / 移动")
                            }
                        }
                        .into(),
                        SharedString::from(format!("@{session}")),
                        div()
                            .w_full()
                            .px_2()
                            .py_1p5()
                            .rounded(px(4.))
                            .bg(palette::recessed(cx))
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.5))
                            .text_size(px(10.5))
                            .line_height(relative(1.42))
                            .child(render_path_row(
                                t!("assistant.transfer_from"),
                                request.source(),
                                cx,
                            ))
                            .child(render_path_row(
                                t!("assistant.transfer_to"),
                                request.destination(),
                                cx,
                            ))
                            .into_any_element(),
                    )
                }
                Proposal::Local(review) => {
                    if review.replaces {
                        risks.push(t!("assistant.risk_overwrite").into());
                    }
                    if review.sensitive {
                        risks.push(t!("assistant.risk_sensitive").into());
                    }
                    (
                        match review.action.writes() {
                            true => t!("assistant.approval_local_write_short"),
                            false => t!("assistant.approval_local_short"),
                        }
                        .into(),
                        review.action.path().display().to_string().into(),
                        render_local_proposal(review, cx).into_any_element(),
                    )
                }
                // 本机命令：标题里点名用的是哪家 shell，正文是逐字的命令。
                Proposal::LocalShell(command) => (
                    t!("assistant.approval_local_shell_short", shell => command.shell.name()).into(),
                    session,
                    render_local_shell_proposal(command, cx).into_any_element(),
                ),
            };

        v_flex()
            .flex_shrink_0()
            .mx_2()
            .mb_1p5()
            .px_2()
            .py_1p5()
            .gap_1p5()
            .rounded(px(6.))
            .border_1()
            .border_color(palette::amber().opacity(0.45))
            .bg(palette::amber().opacity(0.08))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .min_w_0()
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .with_size(px(13.))
                            .flex_shrink_0()
                            .text_color(palette::amber()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.5))
                            .font_semibold()
                            .text_color(palette::amber())
                            .child(kind_title),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.5))
                            .text_color(palette::idle(cx))
                            .child(target_label),
                    )
                    .children(risks.into_iter().map(|risk| {
                        div()
                            .flex_shrink_0()
                            .px_1()
                            .py(px(1.))
                            .rounded(px(3.))
                            .bg(palette::coral().opacity(0.16))
                            .border_1()
                            .border_color(palette::coral().opacity(0.45))
                            .text_size(px(9.5))
                            .font_medium()
                            .text_color(palette::coral())
                            .child(risk)
                    })),
            )
            .child(body)
            .child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .when_some(note, |this, note| {
                        this.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(10.))
                                .text_color(palette::idle(cx))
                                .child(note),
                        )
                    })
                    .child(
                        Button::new("assistant-deny")
                            .ml_auto()
                            .flex_shrink_0()
                            .outline()
                            .xsmall()
                            .icon(IconName::Close)
                            .label(t!("assistant.deny"))
                            .on_click(cx.listener(|this, _, _, cx| this.decide(false, cx))),
                    )
                    .child(
                        Button::new("assistant-approve")
                            .flex_shrink_0()
                            .primary()
                            .xsmall()
                            .icon(IconName::Check)
                            .label(approve_label)
                            .on_click(cx.listener(|this, _, _, cx| this.decide(true, cx))),
                    ),
            )
    }

    /// 紧凑输入卡：多行输入框（[`Textarea`]）在上，瘦身后的模式/模型/强度/发送条在下。
    fn render_composer(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.composer.focus_handle(cx).is_focused(window);
        let mode = ExecutionMode::from_auto(assistant_config::global().auto_execute);
        let disconnected = self.host_of.is_some() && self.session.get().is_none();
        let this = cx.entity().downgrade();

        div().flex_shrink_0().px_2().pb_2().child(
            v_flex()
                .w_full()
                .gap_1()
                .px_1p5()
                .pt_1p5()
                .pb_1()
                .rounded(px(7.))
                .border_1()
                .border_color(match focused {
                    true => palette::blue(),
                    false => cx.theme().border,
                })
                .bg(palette::surface(cx))
                .when(focused, |this| this.focus_ring_style(window, cx))
                .when(!self.drafts.is_empty(), |this| {
                    this.child(self.render_drafts(cx))
                })
                .child(
                    Textarea::new(&self.composer)
                        .small()
                        .appearance(false)
                        .w_full()
                        .on_paste(move |item, window, cx| {
                            this.update(cx, |this, cx| this.paste_into_composer(item, window, cx))
                                .unwrap_or(false)
                        }),
                )
                .child(
                    h_flex()
                        .h(px(24.))
                        .gap_0p5()
                        .items_center()
                        .min_w_0()
                        .child(
                            ExecutionModeMenu::new("assistant-execution-mode", mode)
                                .on_change(Self::set_execution_mode),
                        )
                        .child(
                            div()
                                .w(px(1.))
                                .h(px(12.))
                                .mx_0p5()
                                .flex_shrink_0()
                                .bg(cx.theme().border),
                        )
                        .children(self.render_model_controls(cx))
                        .child(
                            self.render_send_button(disconnected, cx)
                                .ml_auto()
                                .flex_shrink_0(),
                        ),
                ),
        )
    }

    /// 输入行上模型键与思考强度键。模型键一直在（一个都没配时写着"未配置
    /// 模型"，点开能直接去设置）；强度键只在当前模型认得思考强度时才摆。
    ///
    /// 画的是 [`Self::model_id`] 现退出来的那个模型（记着的删了就退到默认），
    /// 和按下发送时真正用上的永远是同一个。
    fn render_model_controls(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let config = assistant_config::global();
        let resolved = config.resolve_model(&self.model_id);
        let groups = config
            .providers
            .iter()
            .filter(|provider| !provider.models.is_empty())
            .map(|provider| ModelGroup {
                provider: provider.display_name(),
                models: provider
                    .models
                    .iter()
                    .map(|model| (model.id.clone().into(), model.name.clone().into()))
                    .collect(),
            })
            .collect();
        let this = cx.entity().downgrade();

        let mut controls = vec![
            ModelMenu::new(
                "assistant-model",
                groups,
                resolved.map(|(_, model)| model.id.clone().into()),
            )
            .on_select({
                let this = this.clone();
                move |model_id, _, cx| {
                    _ = this.update(cx, |this, cx| this.choose_model(model_id, cx));
                }
            })
            .on_manage(|_, cx| LlmConfigWindow::open(cx))
            .into_any_element(),
        ];
        if let Some((_, model)) = resolved
            && let Some(current) = model.effort(self.effort)
        {
            let model_id = SharedString::from(model.id.clone());
            controls.push(
                ThinkingEffortMenu::new("assistant-thinking", model.efforts.clone(), current)
                    .on_change(move |effort, _, cx| {
                        let model_id = model_id.clone();
                        _ = this.update(cx, |this, cx| this.choose(model_id, Some(effort), cx));
                    })
                    .into_any_element(),
            );
        }
        controls
    }

    /// 发送键，运行中换成停止键；绑定的会话断开时置灰。
    fn render_send_button(&self, disconnected: bool, cx: &mut Context<Self>) -> Button {
        if self.running {
            Button::new("assistant-stop")
                .outline()
                // 图标按这一档算（见 [`STOP_ICON_BOX`]），圆按下一行。
                .with_size(STOP_ICON_BOX)
                .size(SEND_BUTTON_SIZE)
                .rounded(SEND_BUTTON_SIZE / 2.)
                .icon(AppIcon::Squircle)
                .tooltip(t!("assistant.stop"))
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else {
            Button::new("assistant-send")
                .primary()
                .with_size(SEND_BUTTON_SIZE)
                .rounded(SEND_BUTTON_SIZE / 2.)
                .icon(IconName::ArrowUp)
                .tooltip(t!("assistant.send"))
                .disabled(disconnected)
                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
        }
    }

    /// 输入框上方那一排贴上的图（40px 紧凑缩略图 + 右端计数）。每张图右上角
    /// 一颗移除键，停在缩略图上看整张。
    fn render_drafts(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.drafts.len();
        h_flex()
            .w_full()
            .pb_1()
            .gap_1p5()
            .items_end()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.5))
            .child(
                AttachmentGroup::new("assistant-drafts")
                    .gap_1p5()
                    .children(self.drafts.iter().map(|draft| {
                        let remove = {
                            let id = draft.id.clone();
                            Button::new(SharedString::from(format!(
                                "assistant-draft-remove-{}",
                                draft.id
                            )))
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip(t!("assistant.remove_image"))
                            .debug_selector(|| DRAFT_REMOVE_SELECTOR.to_string())
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_draft(&id, cx)))
                        };
                        let card = Attachment::new()
                            .axis(Axis::Vertical)
                            .small()
                            .w(DRAFT_THUMB)
                            .status(match draft.image {
                                Some(_) => AttachmentStatus::Complete,
                                None => AttachmentStatus::Processing,
                            })
                            .media(match &draft.image {
                                Some(image) => AttachmentMedia::new().src(image.image()),
                                None => AttachmentMedia::new().overlay(Spinner::new().small()),
                            })
                            .actions(AttachmentActions::new().child(remove));
                        match &draft.image {
                            Some(image) => preview_on_hover(
                                SharedString::from(format!("assistant-draft-preview-{}", draft.id)),
                                image,
                                card,
                            ),
                            None => card.into_any_element(),
                        }
                    })),
            )
            .child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(10.))
                    .text_color(palette::idle(cx))
                    .child(format!("{count} / {MAX_DRAFTS}")),
            )
    }
}

impl AssistantPanel {
    /// 右栏里的标题行（36px）。自动执行警示已收拢到紧邻下方的上下文细带里，
    /// 顶栏腾出更多横向空间完整显示自动生成的简短标题。
    fn render_sidebar_header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.conversation_title();
        h_flex()
            .flex_shrink_0()
            .h(HEADER_HEIGHT)
            .px(GUTTER)
            .gap_1()
            .items_center()
            .border_b_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                Icon::new(AppIcon::Sparkles)
                    .with_size(px(15.))
                    .flex_shrink_0()
                    .text_color(palette::teal()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.render_conversation_menu(title, cx)),
            )
            .child(
                Button::new("assistant-new-chat")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(t!("assistant.new_chat"))
                    .disabled(self.running)
                    .on_click(cx.listener(|this, _, _, cx| this.new_conversation(cx))),
            )
            .child(
                Button::new("assistant-delete-chat")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(AppIcon::Trash))
                    .tooltip(t!("assistant.delete_chat"))
                    .disabled(self.running || self.active.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.delete_conversation(cx))),
            )
            .child(
                right_collapse_button()
                    .on_click(|_, window, cx| Workspace::collapse_session_tools(window, cx)),
            )
    }
}

impl BasePanel for AssistantPanel {
    fn panel_name(&self) -> &'static str {
        "AssistantPanel"
    }

    /// 关不掉：这块面板没有"另一份"，关掉就只能重新建一个，而它还攥着这一场
    /// 运行和那格当前会话。收起来（整条右栏一起）足够了 —— 右活动栏上再按一次
    /// 助手那颗，或它标题行右端那颗朝右的箭头。
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for AssistantPanel {
    /// 标签条上的标题：图标 + 当前对话，点开换一段。
    ///
    /// **所以不能实现 [`Panel::tab_name`]。** 它不是"放不下时才用的短名"：
    /// `render_tabs` 一看它有值就整个换掉标题元素，一个纯字符串，菜单连画
    /// 都不画。栽过一次，`the_tab_bar_keeps_the_conversation_menu` 守着它。
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.conversation_title();
        h_flex()
            .items_center()
            .gap_1p5()
            .child(
                Icon::new(AppIcon::Sparkles)
                    .with_size(px(15.))
                    .flex_shrink_0()
                    .text_color(palette::teal()),
            )
            .child(self.render_conversation_menu(title, cx))
    }

    /// 自动执行亮一块警示牌：停进 Dock 时由标签条代画。
    fn title_suffix(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<impl IntoElement> {
        assistant_config::global().auto_execute.then(|| {
            div()
                .flex_shrink_0()
                .px_1p5()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .bg(palette::amber().opacity(0.15))
                .text_color(palette::amber())
                .child(t!("assistant.auto_badge"))
        })
    }

    /// 标签条右端那两颗：新开一段、删掉这一段。样式归 Dock（它统一按
    /// `xsmall().ghost()` 画），这里只说是哪两件事。
    fn toolbar_buttons(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<Vec<Button>> {
        Some(vec![
            Button::new("assistant-new-chat")
                .icon(IconName::Plus)
                .tooltip(t!("assistant.new_chat"))
                .disabled(self.running)
                .on_click(cx.listener(|this, _, _, cx| this.new_conversation(cx))),
            Button::new("assistant-delete-chat")
                .icon(Icon::new(AppIcon::Trash))
                .tooltip(t!("assistant.delete_chat"))
                .disabled(self.running || self.active.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.delete_conversation(cx))),
        ])
    }

    /// 自己贴着边排（输入行有自己的内边距），不要 Dock 再给一层。
    fn inner_padding(&self, _: &App) -> bool {
        false
    }
}

impl Render for AssistantPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disconnected = self.host_of.is_some() && self.session.get().is_none();

        v_flex()
            .id("assistant-panel")
            .size_full()
            .bg(cx.theme().background)
            .when(self.sidebar, |this| this.child(self.render_sidebar_header(cx)))
            .child(self.render_context_ribbon(cx))
            .child(div().flex_1().min_h_0().child(self.render_transcript(cx)))
            // 运行指示：泵还开着、没在等审核、也还没开口说话（或者流出思考）
            // 时，说明模型在等首字或者命令在跑。字一旦流出来，那行字本身就是
            // 进度，不必再转圈。
            .when(
                self.running
                    && self.pending.is_none()
                    && self.streaming.is_none()
                    && self.reasoning.is_none(),
                |this| {
                    this.child(
                        h_flex()
                            .flex_shrink_0()
                            .gap_1p5()
                            .px_2p5()
                            .pb_1p5()
                            .items_center()
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground)
                            .child(Spinner::new().small())
                            .child(t!("assistant.thinking")),
                    )
                },
            )
            .map(|this| match self.pending.as_ref() {
                Some(pending) => this.child(self.render_approval(pending, cx)),
                None => this,
            })
            .when(disconnected && !self.running && self.pending.is_none(), |this| {
                this.child(self.render_disconnected_notice(cx))
            })
            .child(self.render_composer(window, cx))
    }
}

/// 一张命令卡片（或一段思考）的开合：现在是摊开的吗，点一下该翻给谁。
///
/// 行渲染器一次只交出一条消息，挑哪种画法的是 [`render_message`] 自己 ——
/// 所以文字消息也会收到一份，只是用不上。
struct Disclosure {
    open: bool,
    /// `Rc` 是给点击回调的：那个回调要 `'static`，而这份开关是每帧现做的。
    toggle: Rc<dyn Fn(&mut App)>,
}

/// 该画脚注的那几条消息：助手每一场的最后一条回复，且那一场已经跑完。
///
/// 一场带工具的运行在屏上是"思考 → 卡片 → 思考 → 回答"好几段，中间那些
/// 片段不是答案 —— 复制键与模型名挂在半句话下面，看着就像这一场已经说完
/// 了。所以脚注只落在这一场的最后一条上；最后一条是卡片（跑到一半被停、
/// 出错）的那一场就没有脚注。哪一段算"最后一条"从排布认：助手的一串消息
/// 以用户的话分界，下一句提问前面那条就是 —— 读回来的旧对话因此和当时屏上
/// 的样子一致，不必另存一个"这是最后一条"的记号。
///
/// 正在跑的那一场整段不画：最后一条是谁，得等运行收口才知道。它从最后一句
/// 提问之后算起 —— 运行期间不许发第二条，所以这个起点是稳的。
fn reply_footers(messages: &[ChatMessage], running: bool) -> HashSet<usize> {
    let run_start = messages
        .iter()
        .rposition(|message| message.role == ChatRole::User)
        .map_or(0, |index| index + 1);
    messages
        .iter()
        .enumerate()
        .filter(|(index, message)| {
            message.role == ChatRole::Assistant
                && matches!(&message.body, MessageBody::Text { .. })
                && messages
                    .get(*index + 1)
                    .is_none_or(|next| next.role != ChatRole::Assistant)
                && !(running && *index >= run_start)
        })
        .map(|(index, _)| index)
        .collect()
}

/// 上下文细带右端的紧凑语义胶囊（`执行中` / `自动执行` / `会话已断开` / `仅本机`）。
fn render_ribbon_pill(icon: Option<AppIcon>, label: impl Into<SharedString>, tone: Hsla) -> impl IntoElement {
    h_flex()
        .h(px(16.))
        .px_1p5()
        .gap_0p5()
        .items_center()
        .rounded(px(3.))
        .bg(tone.opacity(0.12))
        .border_1()
        .border_color(tone.opacity(0.32))
        .text_size(px(10.))
        .font_medium()
        .text_color(tone)
        .when_some(icon, |this, icon| {
            this.child(Icon::new(icon).with_size(px(10.)).flex_shrink_0())
        })
        .child(label.into())
}

/// 这一行是不是属于"执行步骤链"（思考 / 命令 / 传输）：连续步骤以左侧细导轨与 3px
/// 紧贴收拢成一组。
fn is_step_body(body: &MessageBody) -> bool {
    matches!(
        body,
        MessageBody::Reasoning { .. } | MessageBody::Command { .. } | MessageBody::Transfer(_)
    )
}

/// 统计当前对话里跑过的命令与传输条数，供吸顶上下文细带右侧展示。
fn count_run_stats(messages: &[ChatMessage]) -> (usize, usize) {
    let mut cmds = 0;
    let mut xfers = 0;
    for message in messages {
        match &message.body {
            MessageBody::Command { .. } => cmds += 1,
            MessageBody::Transfer(_) => xfers += 1,
            _ => {}
        }
    }
    (cmds, xfers)
}

fn format_run_stats(cmds: usize, xfers: usize) -> SharedString {
    match (cmds > 0, xfers > 0) {
        (true, true) => format!(
            "{} · {}",
            t!("assistant.stats_cmds", count => cmds),
            t!("assistant.stats_xfers", count => xfers),
        )
        .into(),
        (true, false) => t!("assistant.stats_cmds", count => cmds).into(),
        (false, true) => t!("assistant.stats_xfers", count => xfers).into(),
        (false, false) => SharedString::default(),
    }
}

/// 从路径末尾取文件名，支持 `/` 与 `\`，空串或根目录退回原文。
fn path_basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

/// 一条消息画成一行（方案 A · 运维流水线）。
///
/// 相比旧版去掉了 `Message` + `Bubble` 多层嵌套 flex：
/// - 用户提问：通栏浅底 + 左侧 2px 蓝条 + 右上悬停浮出复制键（零常驻占位）；
/// - 助手回复：通栏 12.5px 紧凑 Markdown + 18px 单行等宽微脚注；
/// - 思考 / 命令 / 传输：收拢到左侧导轨下，折叠态 21–26px 单行。
#[allow(clippy::too_many_arguments)]
fn render_message(
    message: &ChatMessage,
    disclosure: Disclosure,
    thinking: bool,
    footer: bool,
    live: Option<&LiveTransfer>,
    bound_session: Option<&SharedString>,
    text_view: Option<&Entity<TextViewState>>,
    cx: &App,
) -> AnyElement {
    match &message.body {
        MessageBody::Text {
            text,
            images,
            tokens_per_sec,
            model,
        } => match message.role {
            ChatRole::User => render_user_message(&message.id, text, images, cx),
            ChatRole::Assistant => render_assistant_text(
                &message.id,
                text,
                model,
                *tokens_per_sec,
                footer,
                text_view,
                cx,
            ),
        },
        MessageBody::Reasoning { text } => {
            render_reasoning(message, text, disclosure, thinking, cx)
        }
        MessageBody::Command {
            command,
            session,
            output,
            status,
        } => render_command_card(
            message,
            command,
            session,
            output,
            *status,
            disclosure,
            bound_session,
            cx,
        ),
        MessageBody::Transfer(card) => render_transfer_card(message, card, live, cx),
    }
}

/// 用户提问：通栏浅底 + 左侧 2px 品牌蓝条；悬停右上浮出复制键，不常驻占高。
/// 只贴图没写字时只画缩略图排、不画复制键。
fn render_user_message(
    message_id: &SharedString,
    text: &SharedString,
    images: &[ChatImage],
    cx: &App,
) -> AnyElement {
    let has_text = !text.is_empty();
    let group: SharedString = format!("assistant-user-{message_id}").into();

    div()
        .group(group.clone())
        .relative()
        .w_full()
        .min_w_0()
        .px_2()
        .py_1p5()
        .rounded_r(px(5.))
        .border_l_2()
        .border_color(palette::blue())
        .bg(palette::surface(cx))
        .when(!images.is_empty(), |this| {
            this.child(
                div()
                    .when(has_text, |this| this.mb_1p5())
                    .child(render_message_images(message_id, images)),
            )
        })
        .when(has_text, |this| {
            this.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(12.5))
                    .line_height(relative(1.46))
                    .text_color(cx.theme().foreground)
                    .child(text.clone()),
            )
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(4.))
                    .rounded(px(4.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .opacity(0.)
                    .group_hover(group, |this| this.opacity(1.))
                    .child(render_copy_button(message_id, text)),
            )
        })
        .into_any_element()
}

/// 助手 Markdown 回复：通栏 12.5px / 1.5 行高，段落收紧到 0.45rem；
/// 仅一场收尾的最后一条挂 18px 单行等宽微脚注（模型名 · 速度 + 右对齐复制键）。
fn render_assistant_text(
    message_id: &SharedString,
    text: &SharedString,
    model: &Option<SharedString>,
    tokens_per_sec: Option<f32>,
    footer: bool,
    text_view: Option<&Entity<TextViewState>>,
    cx: &App,
) -> AnyElement {
    let has_text = !text.is_empty();
    let with_footer = has_text && footer;

    div()
        .w_full()
        .min_w_0()
        .when(has_text, |this| {
            let view = match text_view {
                Some(state) => TextView::new(state),
                None => TextView::markdown(message_id.clone(), text.clone()),
            };
            this.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(12.5))
                    .line_height(relative(1.5))
                    .text_color(cx.theme().foreground)
                    .child(view.style(TextViewStyle::default().paragraph_gap(rems(0.45)))),
            )
        })
        .when(with_footer, |this| {
            let has_both = model.is_some() && tokens_per_sec.is_some();
            this.child(
                h_flex()
                    .mt_1()
                    .h(px(18.))
                    .gap_1p5()
                    .items_center()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(10.))
                    .text_color(palette::idle(cx))
                    .when_some(model.clone(), |this, model| {
                        this.child(render_model_name(model))
                    })
                    .when(has_both, |this| this.child("·"))
                    .when_some(tokens_per_sec, |this, speed| {
                        this.child(render_speed(speed))
                    })
                    .child(
                        div()
                            .ml_auto()
                            .flex_shrink_0()
                            .child(render_copy_button(message_id, text)),
                    ),
            )
        })
        .into_any_element()
}

/// 一条提问贴着的那几张图：44px 定死边长的紧凑缩略图，左起排、放不下折行，
/// 停上去看整张。
fn render_message_images(message_id: &SharedString, images: &[ChatImage]) -> impl IntoElement {
    h_flex()
        .max_w_full()
        .flex_wrap()
        .gap_1p5()
        .children(images.iter().enumerate().map(|(index, image)| {
            preview_on_hover(
                SharedString::from(format!("assistant-image-{message_id}-{index}")),
                image,
                Attachment::new()
                    .axis(Axis::Vertical)
                    .small()
                    .w(MESSAGE_THUMB)
                    .media(AttachmentMedia::new().src(image.image())),
            )
        }))
}

/// 给一块缩略图套上悬停预览：整张图按比例缩进 [`PREVIEW_EDGE`] 见方，下面
/// 一行写着尺寸与格式 —— 发出去的就是这一张，用户该看得见模型会看到什么。
fn preview_on_hover(
    id: impl Into<ElementId>,
    image: &ChatImage,
    trigger: impl IntoElement + 'static,
) -> AnyElement {
    let scale = (PREVIEW_EDGE / image.width().max(image.height()).max(1) as f32).min(1.);
    let (width, height) = (
        (image.width() as f32 * scale).max(1.),
        (image.height() as f32 * scale).max(1.),
    );
    let source = image.image();
    let caption: SharedString = format!(
        "{} × {} · {}",
        image.width(),
        image.height(),
        match image.is_png() {
            true => "PNG",
            false => "JPEG",
        }
    )
    .into();

    HoverCard::new(id)
        .anchor(Anchor::BottomCenter)
        .trigger(trigger)
        .content(move |_, _, cx| {
            v_flex()
                .gap_1p5()
                .child(img(source.clone()).w(px(width)).h(px(height)).rounded_md())
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(caption.clone()),
                )
        })
        .into_any_element()
}

/// 剪贴板里能当图贴上来的东西：嵌在剪贴板里的图本身（截图工具、浏览器
/// "复制图片"），以及复制下来的图片文件（资源管理器里 Ctrl+C）。字不算。
fn clipboard_images(item: &ClipboardItem) -> Vec<Incoming> {
    item.entries()
        .iter()
        .flat_map(|entry| match entry {
            ClipboardEntry::Image(image) => vec![Incoming::Bytes(image.bytes().to_vec())],
            ClipboardEntry::ExternalPaths(paths) => paths
                .paths()
                .iter()
                .filter(|path| looks_like_image(path))
                .map(|path| Incoming::File(path.clone()))
                .collect(),
            ClipboardEntry::String(_) => Vec::new(),
        })
        .collect()
}

/// 把这条消息的原文复制走（Markdown 源码）。
fn render_copy_button(id: &SharedString, text: &SharedString) -> Button {
    let text = text.clone();
    Button::new(SharedString::from(format!("assistant-copy-{id}")))
        .ghost()
        .xsmall()
        .icon(IconName::Copy)
        .tooltip(t!("assistant.copy"))
        .debug_selector(|| COPY_SELECTOR.to_string())
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            window.push_notification(t!("assistant.copied"), cx);
        })
}

/// 一条回复是哪个模型说的，写在微脚注左侧：`glm-4.5`。
fn render_model_name(model: SharedString) -> impl IntoElement {
    div()
        .min_w_0()
        .truncate()
        .debug_selector(|| MODEL_SELECTOR.to_string())
        .child(model)
}

/// 一条回复的输出速度，写在微脚注左侧：`42.5 tok/s`。
fn render_speed(tokens_per_sec: f32) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .debug_selector(|| SPEED_SELECTOR.to_string())
        .child(format!("{tokens_per_sec:.1} tok/s"))
}

/// 模型的一段思考：21px 紧凑单行把手（完成态附带字数），摊开时下方是 11.5px 灰字。
/// 外层是 block `div()`：零多余 flex 嵌套。
fn render_reasoning(
    message: &ChatMessage,
    text: &SharedString,
    disclosure: Disclosure,
    thinking: bool,
    cx: &App,
) -> AnyElement {
    let Disclosure { open, toggle } = disclosure;
    let idle = palette::idle(cx);
    let char_count = text.chars().count();

    div()
        .w_full()
        .min_w_0()
        .child(
            h_flex()
                .id(SharedString::from(format!(
                    "assistant-reasoning-head-{}",
                    message.id
                )))
                .h(px(21.))
                .gap_1()
                .items_center()
                .text_size(px(11.))
                .text_color(idle)
                .cursor_pointer()
                .debug_selector(|| REASONING_HEAD_SELECTOR.to_string())
                .on_click(move |_, _, cx| toggle(cx))
                .child(
                    Icon::new(match open {
                        true => IconName::ChevronDown,
                        false => IconName::ChevronRight,
                    })
                    .with_size(px(11.))
                    .flex_shrink_0(),
                )
                .child(match thinking {
                    true => ShimmerText::new(t!("assistant.reasoning_live"))
                        .id(SharedString::from(format!(
                            "assistant-reasoning-shimmer-{}",
                            message.id
                        )))
                        .into_any_element(),
                    false => div()
                        .child(t!("assistant.reasoning_done"))
                        .into_any_element(),
                })
                .when(!thinking && char_count > 0, |this| {
                    this.child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.))
                            .text_color(idle.opacity(0.8))
                            .child(format!(
                                "· {}",
                                t!("assistant.reasoning_chars", count => char_count)
                            )),
                    )
                }),
        )
        .when(open && !text.is_empty(), |this| {
            this.child(
                div()
                    .mt_0p5()
                    .mb_1()
                    .ml(px(14.))
                    .pl_2()
                    .py_1()
                    .border_l_2()
                    .border_color(cx.theme().border)
                    .text_size(px(11.5))
                    .line_height(relative(1.48))
                    .text_color(cx.theme().muted_foreground)
                    .debug_selector(|| REASONING_BODY_SELECTOR.to_string())
                    .child(text.clone()),
            )
        })
        .into_any_element()
}

/// 命令执行步骤条（方案 A）：
///
/// - **折叠态固定 26px 单行 `h_flex`**（从原先 68px 压到 26px，且省掉两层嵌套 `v_flex`）：
///   `[状态图标] [可选作用域标] $ 命令截断... [21L / 失败 / 已拒绝] [▸]`
/// - 与当前绑定会话同台的远端命令不重复印主机名；只有"本机"或历史跨主机记录挂青蓝徽标。
/// - 点击整行展开完整命令与凹陷等宽输出盒。
#[allow(clippy::too_many_arguments)]
fn render_command_card(
    message: &ChatMessage,
    command: &SharedString,
    session: &SharedString,
    output: &SharedString,
    status: CommandStatus,
    disclosure: Disclosure,
    bound_session: Option<&SharedString>,
    cx: &App,
) -> AnyElement {
    let (icon, tone, border_tone) = match status {
        CommandStatus::Ok => (
            IconName::CircleCheck,
            palette::green(),
            cx.theme().border.opacity(0.65),
        ),
        CommandStatus::Failed => (
            IconName::CircleX,
            palette::coral(),
            palette::coral().opacity(0.35),
        ),
        CommandStatus::Denied => (
            IconName::TriangleAlert,
            palette::amber(),
            palette::amber().opacity(0.35),
        ),
    };

    let Disclosure { open, toggle } = disclosure;
    let is_local = session == &crate::assistant::local::local_label();
    // 只有非当前绑定主机（如"本机"或切换前别的机器）才挂作用域小标，去掉重复噪音。
    let show_scope =
        !session.is_empty() && (is_local || bound_session.is_some_and(|bound| bound != session));
    let output_lines = if output.is_empty() {
        0
    } else {
        output.lines().count()
    };

    let right_meta: Option<(SharedString, Hsla)> = match status {
        CommandStatus::Failed => Some((t!("assistant.status_failed").into(), palette::coral())),
        CommandStatus::Denied => Some((t!("assistant.status_denied").into(), palette::amber())),
        CommandStatus::Ok if output_lines > 0 => {
            Some((format!("{output_lines}L").into(), palette::idle(cx)))
        }
        CommandStatus::Ok => None,
    };

    div()
        .id(SharedString::from(format!(
            "assistant-command-{}",
            message.id
        )))
        .w_full()
        .min_w_0()
        .rounded(px(5.))
        .border_1()
        .border_color(border_tone)
        .bg(palette::surface(cx))
        .overflow_hidden()
        .child(
            h_flex()
                .id(SharedString::from(format!(
                    "assistant-command-head-{}",
                    message.id
                )))
                .h(px(26.))
                .w_full()
                .min_w_0()
                .px(px(7.))
                .gap_1p5()
                .items_center()
                .cursor_pointer()
                .debug_selector(|| CARD_HEAD_SELECTOR.to_string())
                .on_click(move |_, _, cx| toggle(cx))
                .child(
                    Icon::new(icon)
                        .with_size(px(12.))
                        .flex_shrink_0()
                        .text_color(tone),
                )
                .when(show_scope, |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .px_1()
                            .rounded(px(3.))
                            .bg(palette::sky().opacity(0.12))
                            .border_1()
                            .border_color(palette::sky().opacity(0.32))
                            .text_size(px(9.5))
                            .font_medium()
                            .text_color(palette::sky())
                            .child(session.clone()),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(cx.theme().foreground)
                        .child(match is_local {
                            true => command.clone(),
                            false => SharedString::from(format!("$ {command}")),
                        }),
                )
                .when_some(right_meta, |this, (text, color)| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.))
                            .text_color(color)
                            .child(text),
                    )
                })
                .child(
                    Icon::new(match open {
                        true => IconName::ChevronDown,
                        false => IconName::ChevronRight,
                    })
                    .with_size(px(11.))
                    .flex_shrink_0()
                    .text_color(palette::idle(cx)),
                ),
        )
        .when(open, |this| {
            let has_output = !output.is_empty();
            let shown: SharedString = if output.chars().count() > OUTPUT_DISPLAY_CHARS {
                let mut clipped: String = output.chars().take(OUTPUT_DISPLAY_CHARS).collect();
                clipped.push('…');
                clipped.into()
            } else {
                output.clone()
            };
            this.child(
                div()
                    .w_full()
                    .min_w_0()
                    .px_2()
                    .py_1p5()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .bg(palette::recessed(cx))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(10.5))
                            .line_height(relative(1.42))
                            .text_color(cx.theme().foreground)
                            .when(has_output, |this| {
                                this.pb_1()
                                    .mb_1()
                                    .border_b_1()
                                    .border_color(cx.theme().border.opacity(0.5))
                            })
                            .child(match is_local {
                                true => command.clone(),
                                false => SharedString::from(format!("$ {command}")),
                            }),
                    )
                    .when(has_output, |this| {
                        this.child(
                            div()
                                .w_full()
                                .min_w_0()
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(10.5))
                                .line_height(relative(1.42))
                                .text_color(cx.theme().muted_foreground)
                                .debug_selector(|| CARD_OUTPUT_SELECTOR.to_string())
                                .child(shown),
                        )
                    }),
            )
        })
        .into_any_element()
}

/// 紧缩传输步骤条：第一行「方向 + 文件名 + 统计/进度」，第二行「源 → 目标」，
/// 传输中底部附 3px 品红进度条。外层 block `div()`，减少 flex 嵌套。
fn render_transfer_card(
    message: &ChatMessage,
    card: &TransferCard,
    live: Option<&LiveTransfer>,
    cx: &App,
) -> AnyElement {
    let (tone, border_tone) = match (live, card.status) {
        (Some(_), _) => (palette::magenta(), palette::magenta().opacity(0.38)),
        (None, CommandStatus::Ok) => (palette::green(), cx.theme().border.opacity(0.65)),
        (None, CommandStatus::Failed) => (palette::coral(), palette::coral().opacity(0.35)),
        (None, CommandStatus::Denied) => (palette::amber(), palette::amber().opacity(0.35)),
    };
    let (icon, direction): (AppIcon, SharedString) = match (card.direction, live.is_some()) {
        (TransferDirection::Upload, false) => (AppIcon::Upload, t!("assistant.transfer_upload").into()),
        (TransferDirection::Download, false) => {
            (AppIcon::Download, t!("assistant.transfer_download").into())
        }
        (TransferDirection::Upload, true) => (AppIcon::Upload, t!("assistant.transfer_running").into()),
        (TransferDirection::Download, true) => {
            (AppIcon::Download, t!("assistant.transfer_running").into())
        }
        // 同上：助手产不出跨服务器复制 / 移动的那一张卡片。
        (TransferDirection::RemoteCopy | TransferDirection::RemoteMove, _) => {
            unreachable!("助手不搬远端到远端的复制 / 移动")
        }
    };

    let filename: SharedString = path_basename(&card.source).to_owned().into();
    let right_stat: (SharedString, Hsla) = match (live, card.status) {
        (Some(live), _) if live.total > 0 => {
            let pct = ((live.transferred as f64 / live.total as f64) * 100.0).min(100.0);
            (
                format!(
                    "{pct:.0}% · {}/{}",
                    human_size(live.transferred),
                    human_size(live.total)
                )
                .into(),
                palette::idle(cx),
            )
        }
        (Some(live), _) => (human_size(live.transferred).into(), palette::idle(cx)),
        (None, CommandStatus::Ok) => (
            t!(
                "assistant.transfer_summary",
                files => card.files,
                size => human_size(card.bytes),
            )
            .into(),
            palette::idle(cx),
        ),
        (None, CommandStatus::Failed) => (t!("assistant.status_failed").into(), palette::coral()),
        (None, CommandStatus::Denied) => (t!("assistant.status_denied").into(), palette::amber()),
    };

    div()
        .id(SharedString::from(format!(
            "assistant-transfer-{}",
            message.id
        )))
        .w_full()
        .min_w_0()
        .px(px(7.))
        .py(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(border_tone)
        .bg(palette::surface(cx))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .min_w_0()
                .child(Icon::new(icon).with_size(px(11.)).flex_shrink_0().text_color(tone))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(10.5))
                        .font_medium()
                        .text_color(tone)
                        .child(direction),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(cx.theme().foreground)
                        .child(filename),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(10.))
                        .text_color(right_stat.1)
                        .child(right_stat.0),
                ),
        )
        .child(
            div()
                .mt_0p5()
                .w_full()
                .min_w_0()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(10.))
                .line_height(relative(1.38))
                .text_color(palette::idle(cx))
                .child(format!("{} → {}", card.source, card.destination)),
        )
        .when_some(live, |this, live| {
            let fraction = match live.total {
                0 => None,
                total => Some((live.transferred as f32 / total as f32).min(1.)),
            };
            this.child(
                div().mt_1().child(
                    Progress::new(SharedString::from(format!(
                        "assistant-transfer-progress-{}",
                        message.id
                    )))
                    .xsmall()
                    .w_full()
                    .value(fraction.unwrap_or(0.) * 100.)
                    .loading(fraction.is_none())
                    .color(palette::magenta()),
                ),
            )
        })
        .when(
            live.is_none() && card.status == CommandStatus::Failed && !card.error.is_empty(),
            |this| {
                this.child(
                    div()
                        .mt_0p5()
                        .text_size(px(10.5))
                        .text_color(palette::coral())
                        .child(card.error.clone()),
                )
            },
        )
        .into_any_element()
}

/// 本机文件操作的审核正文：做什么（一行等宽字），要写的话再带上正文开头；
/// 覆盖与敏感告警已经前置到审批标题右端的徽标里，正文只专心交代内容。
fn render_local_proposal(review: &LocalReview, cx: &App) -> impl IntoElement {
    let preview = match &review.action {
        LocalAction::Write { content, .. } => {
            let mut lines = content.lines();
            let mut shown: String = lines
                .by_ref()
                .take(WRITE_PREVIEW_LINES)
                .collect::<Vec<_>>()
                .join("\n");
            if shown.chars().count() > OUTPUT_DISPLAY_CHARS {
                shown = shown.chars().take(OUTPUT_DISPLAY_CHARS).collect();
                shown.push('…');
            } else if lines.next().is_some() {
                shown.push_str("\n…");
            }
            Some(shown)
        }
        _ => None,
    };

    div()
        .w_full()
        .px_2()
        .py_1p5()
        .rounded(px(4.))
        .bg(palette::recessed(cx))
        .border_1()
        .border_color(cx.theme().border.opacity(0.5))
        .text_size(px(10.5))
        .line_height(relative(1.42))
        .child(
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .child(review.action.describe()),
        )
        .when_some(preview, |this, preview| {
            this.child(
                div()
                    .mt_1()
                    .pt_1()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.6))
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(preview),
            )
        })
}

/// 本机命令的审核正文：逐字的命令（等宽、可折行）。
fn render_local_shell_proposal(command: &LocalCommand, cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .px_2()
        .py_1p5()
        .rounded(px(4.))
        .bg(palette::recessed(cx))
        .border_1()
        .border_color(cx.theme().border.opacity(0.5))
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(10.5))
        .line_height(relative(1.42))
        .child(command.command.clone())
}

/// 一行路径：左边一个小标签（从 / 到），右边是等宽的路径，长了就折行 ——
/// 路径的尾巴（文件名）恰恰是最要紧的那一截，截掉它不如多占一行。
fn render_path_row(
    label: impl Into<SharedString>,
    path: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .min_w_0()
        .gap_1p5()
        .items_start()
        .child(
            div()
                .flex_shrink_0()
                .text_color(palette::idle(cx))
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(cx.theme().mono_font_family.clone())
                .child(path.into()),
        )
}

#[cfg(test)]
#[path = "../../tests/ui/panels/assistant.rs"]
mod tests;
