use super::*;
use crate::assistant::{ProviderProxy, ProviderProxyMode, ProviderProxyScheme};

/// 在 `Root` 内挂起 [`LlmConfigWindow`]，Sheet / Dialog / Notification 层都能真实渲染。
fn open_test_window(
    cx: &mut gpui_kit::TestAppContext,
) -> (Entity<LlmConfigWindow>, &mut gpui_kit::VisualTestContext) {
    cx.update(gpui_kit::init);
    let mut shell = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| LlmConfigWindow::new(window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (shell, cx)
}

/// 零服务商时呈现 6 格预设起手面板，点击一键添加后进入主从双栏并自动选中。
#[gpui_kit::test]
fn empty_window_draws_onboarding_and_adds_preset(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    assistant_config::set_global(AssistantConfig::default());

    let (shell, cx) = open_test_window(cx);
    shell.read_with(cx, |shell, _| {
        assert!(shell.current_provider().is_none());
    });

    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.add_provider(Some(&PRESETS[1]), window, cx);
        });
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    shell.read_with(cx, |shell, cx| {
        let current = shell.current_provider().expect("应已选中新添加的服务商");
        assert_eq!(current.name, "Anthropic");
        assert_eq!(shell.inputs.name.read(cx).value(), "Anthropic");
    });
    let config = assistant_config::global();
    assert_eq!(config.providers.len(), 1);
    assert!(
        !config.default_model.is_empty(),
        "首家预填自带模型时自动设为默认模型"
    );
}

/// 主从双栏默认选中第一家并预填输入框；切到另一家时输入框全部重填。
#[gpui_kit::test]
fn master_detail_switches_providers_and_refills_inputs(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    assistant_config::set_global(AssistantConfig {
        providers: vec![
            Provider {
                id: "relay".into(),
                name: "Relay".into(),
                protocol: ProviderProtocol::OpenAi,
                base_url: "https://relay.example.com/v1".into(),
                api_key: "sk-relay".into(),
                thinking_switch: ThinkingSwitch::EnableThinking,
                proxy: ProviderProxy {
                    mode: ProviderProxyMode::Custom,
                    scheme: ProviderProxyScheme::Http,
                    host: "10.20.0.5".into(),
                    port: 8080,
                    username: "ops".into(),
                    password: "pw".into(),
                },
                models: vec![ModelConfig {
                    id: "a".into(),
                    name: "model-a".into(),
                    vision: true,
                    efforts: vec![ThinkingEffort::Low, ThinkingEffort::High],
                    max_tokens: Some(64_000),
                }],
            },
            Provider {
                id: "claude".into(),
                protocol: ProviderProtocol::Anthropic,
                api_key: "sk-ant".into(),
                ..Default::default()
            },
        ],
        default_model: "a".into(),
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);
    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.inputs.name.read(cx).value(), "Relay");
        assert_eq!(shell.inputs.api_key.read(cx).value(), "sk-relay");
        assert_eq!(shell.inputs.proxy_host.read(cx).value(), "10.20.0.5");
        assert_eq!(shell.inputs.proxy_port.read(cx).value(), "8080");
    });

    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.select_provider("claude".into(), window, cx);
        });
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.inputs.name.read(cx).value(), "");
        assert_eq!(shell.inputs.api_key.read(cx).value(), "sk-ant");
        assert_eq!(shell.inputs.proxy_host.read(cx).value(), "");
        assert_eq!(shell.inputs.proxy_port.read(cx).value(), "");
    });
}

/// 改名与改代理只写选中的那一家：切换重填不会把上一家的值串写过来。
#[gpui_kit::test]
fn typing_writes_only_the_selected_provider(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    let provider = |id: &str| Provider {
        id: id.into(),
        name: id.into(),
        base_url: format!("https://{id}.example.com"),
        ..Default::default()
    };
    assistant_config::set_global(AssistantConfig {
        providers: vec![provider("one"), provider("two")],
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.select_provider("two".into(), window, cx);
            shell.inputs.name.update(cx, |input, cx| {
                input.set_value("Two!", window, cx);
                cx.emit(InputEvent::Change);
            });
        });
    });

    let config = assistant_config::global();
    assert_eq!(config.providers[0].name, "one");
    assert_eq!(config.providers[0].base_url, "https://one.example.com");
    assert_eq!(config.providers[1].name, "Two!");
    assert_eq!(config.providers[1].base_url, "https://two.example.com");
}

/// 供应商维度代理切换四档均正常绘制，且切走再切回自定义时保留原填字段。
#[gpui_kit::test]
fn provider_proxy_modes_preserve_custom_fields_and_report_health(
    cx: &mut gpui_kit::TestAppContext,
) {
    let _guard = assistant_config::exclusive_for_test();
    let _proxy_guard = proxy::exclusive_for_test();
    assistant_config::set_global(AssistantConfig {
        providers: vec![Provider {
            id: "p1".into(),
            name: "Anthropic".into(),
            protocol: ProviderProtocol::Anthropic,
            api_key: "sk-ant".into(),
            proxy: ProviderProxy {
                mode: ProviderProxyMode::Custom,
                scheme: ProviderProxyScheme::Socks5,
                host: "127.0.0.1".into(),
                port: 1080,
                username: "u".into(),
                password: "p".into(),
            },
            models: vec![ModelConfig {
                id: "m1".into(),
                name: "claude-sonnet-4-5".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);

    for mode in ProviderProxyMode::ALL {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| shell.set_proxy_mode(mode, cx));
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // 切回 Custom 后，先前填的地址/端口/认证丝毫不丢。
    let saved = assistant_config::global().providers[0].proxy.clone();
    assert_eq!(saved.mode, ProviderProxyMode::Custom);
    assert_eq!(saved.host, "127.0.0.1");
    assert_eq!(saved.port, 1080);
    assert_eq!(saved.username, "u");
    assert_eq!(saved.password, "p");

    // 协议切换为 HTTP 照样落库并可画。
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_proxy_scheme(ProviderProxyScheme::Http, window, cx);
        });
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        assistant_config::global().providers[0].proxy.scheme,
        ProviderProxyScheme::Http
    );

    // 端口清空后健康检查报代理不完整。
    let mut broken = assistant_config::global().providers[0].clone();
    broken.proxy.port = 0;
    let health = provider_health(&broken);
    assert!(!health.ready);
    assert!(health.proxy_warn);
}

/// 右侧抽屉模型表单：打开时预填，提交后写回服务商并自动收起抽屉。
#[gpui_kit::test]
fn model_sheet_editor_prefills_and_saves(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    assistant_config::set_global(AssistantConfig {
        providers: vec![Provider {
            id: "relay".into(),
            name: "Relay".into(),
            models: vec![ModelConfig {
                id: "a".into(),
                name: "model-a".into(),
                max_tokens: Some(64_000),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let model = assistant_config::global().providers[0].models[0].clone();
            shell.open_model_sheet("relay".into(), Some(model), window, cx);
        });
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let form = shell.read_with(cx, |shell, _| {
        let sheet = shell.active_sheet.as_ref().expect("抽屉已打开");
        assert_eq!(sheet.provider_id, "relay");
        assert_eq!(sheet.model_id, "a");
        sheet.form.clone()
    });

    // 清空原列表再提交，确认表单按编辑内容写回并关掉抽屉。
    cx.update(|_, cx| {
        update_provider("relay", cx, |provider| provider.models.clear());
    });
    cx.update(|window, cx| {
        form.update(cx, |form, cx| form.submit(window, cx));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    shell.read_with(cx, |shell, _| {
        assert!(shell.active_sheet.is_none());
    });
    let config = assistant_config::global();
    assert_eq!(config.providers[0].models.len(), 1);
    assert_eq!(config.providers[0].models[0].name, "model-a");
    assert_eq!(config.providers[0].models[0].max_tokens, Some(64_000));
}

/// 记着的服务商 id 被删了时自动回退第一家，不会渲染成空白。
#[gpui_kit::test]
fn missing_selected_provider_falls_back_to_first(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    assistant_config::set_global(AssistantConfig {
        providers: vec![Provider {
            id: "relay".into(),
            name: "Relay".into(),
            ..Default::default()
        }],
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.select_provider("gone".into(), window, cx);
        });
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.current_provider().unwrap().id, "relay");
    });
}

/// 显式切换默认模型直接更新全局配置中的 `default_model`。
#[gpui_kit::test]
fn setting_default_model_updates_config(cx: &mut gpui_kit::TestAppContext) {
    let _guard = assistant_config::exclusive_for_test();
    assistant_config::set_global(AssistantConfig {
        providers: vec![Provider {
            id: "p1".into(),
            name: "P1".into(),
            models: vec![
                ModelConfig {
                    id: "m1".into(),
                    name: "m-one".into(),
                    ..Default::default()
                },
                ModelConfig {
                    id: "m2".into(),
                    name: "m-two".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        default_model: "m1".into(),
        ..Default::default()
    });

    let (shell, cx) = open_test_window(cx);
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_default_model("m2".into(), cx);
        });
    });
    assert_eq!(assistant_config::global().default_model, "m2");
}

/// 展示辅助函数：token 短写、服务商缩写与思考档位微章。
#[test]
fn display_helpers_format_compact_labels() {
    assert_eq!(short_tokens(8_192), "8k");
    assert_eq!(short_tokens(64_000), "64k");
    assert_eq!(short_tokens(128_000), "128k");
    assert_eq!(short_tokens(12_345), "12345");

    assert_eq!(provider_monogram("Anthropic").as_ref(), "AN");
    assert_eq!(provider_monogram("OpenAI Responses").as_ref(), "OR");
    assert_eq!(provider_monogram("千问 · DashScope").as_ref(), "千");
    assert_eq!(provider_monogram("").as_ref(), "AI");

    assert!(format_efforts_badge(&[]).is_none());
    assert!(format_efforts_badge(&[ThinkingEffort::None, ThinkingEffort::High]).is_some());
    assert_eq!(
        format_efforts_badge(&[ThinkingEffort::Low, ThinkingEffort::Medium])
            .unwrap()
            .as_ref(),
        "low / medium"
    );
}
