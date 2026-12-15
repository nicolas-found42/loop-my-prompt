mod cloud;
mod compare;
mod contract;
mod decision;
#[cfg(test)]
mod evaluation;
mod lab;
mod pipeline;
mod reasoning;
mod review;
use arboard::Clipboard;
use muda::{Menu, PredefinedMenuItem as Item, Submenu};
use reasoning::{Preferences, Think};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::macos::WindowBuilderExtMacOS,
    window::WindowBuilder,
};
use wry::{NewWindowResponse, WebViewBuilder};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Request {
    Models {
        provider: Option<String>,
        revision: u64,
    },
    Intensity {
        mode: review::Mode,
    },
    Select {
        model: String,
    },
    Reasoning {
        model: String,
        revision: u64,
    },
    Remember {
        model: String,
        think: Option<Think>,
    },
    Rewrite(Box<pipeline::Input>),
    Lab {
        command: lab::Command,
    },
    Trial {
        id: u64,
        model: String,
        think: Option<Think>,
    },
    Cancel,
    Copy {
        text: String,
    },
    Paste,
    Drag,
    Zoom,
}

enum EventData {
    Request(Request),
    Reply(Value),
    Evaluated(u64, Box<decision::Result<lab::Trial>>),
    Options {
        model: String,
        revision: u64,
        result: Result<reasoning::Options, &'static str>,
    },
}

fn settings() -> Option<PathBuf> {
    std::env::home_dir()
        .map(|home| home.join("Library/Application Support/Loop My Prompt/model.txt"))
}

fn saved_mode() -> review::Mode {
    settings()
        .and_then(|p| fs::read(p.with_file_name("intelligence.json")).ok())
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
fn save_mode(mode: review::Mode) -> std::io::Result<()> {
    let path = settings()
        .ok_or(std::io::ErrorKind::NotFound)?
        .with_file_name("intelligence.json");
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(&mode)?)?;
    fs::rename(tmp, path)
}
fn preference_path() -> Option<PathBuf> {
    settings().map(|path| path.with_file_name("reasoning.json"))
}

fn save_model(model: &str) -> std::io::Result<()> {
    let path = settings().ok_or(std::io::ErrorKind::NotFound)?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, model)
}

fn menu() -> muda::Result<Menu> {
    let app = Submenu::with_items(
        "Loop My Prompt",
        true,
        &[
            &Item::about(Some("About Loop My Prompt"), None),
            &Item::separator(),
            &Item::hide(None),
            &Item::hide_others(None),
            &Item::separator(),
            &Item::quit(Some("Quit Loop My Prompt")),
        ],
    )?;
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &Item::undo(None),
            &Item::redo(None),
            &Item::separator(),
            &Item::cut(None),
            &Item::copy(None),
            &Item::paste(None),
            &Item::select_all(None),
        ],
    )?;
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &Item::minimize(None),
            &Item::fullscreen(None),
            &Item::close_window(None),
        ],
    )?;
    Menu::with_items(&[&app, &edit, &window])
}

fn html() -> String {
    include_str!("../ui/index.html")
        .replace("/*STYLES*/", include_str!("../ui/style.css"))
        .replace("/*SCRIPT*/", include_str!("../ui/app.js"))
}

#[cfg(feature = "smoke")]
const LONG_MODEL: &str = "opencode-go::deepseek-v4.1-flash";

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let client = cloud::client();
    let event_loop = EventLoopBuilder::<EventData>::with_user_event().build();
    let smoke = cfg!(feature = "smoke") && std::env::var("LOOP_SMOKE").as_deref() == Ok("1");
    #[cfg(feature = "smoke")]
    let long = smoke && std::env::var("LOOP_SMOKE_LONG").as_deref() == Ok("1");
    let window = WindowBuilder::new()
        .with_title("Loop My Prompt")
        .with_inner_size(LogicalSize::new(1080., 704.))
        .with_min_inner_size(LogicalSize::new(820., 500.))
        .with_title_hidden(true)
        .with_titlebar_transparent(true)
        .with_fullsize_content_view(true)
        .with_traffic_light_inset(LogicalPosition::new(21., 31.))
        .with_focused(!smoke)
        .with_visible(!smoke)
        .build(&event_loop)
        .unwrap();
    let menu = menu().unwrap();
    menu.init_for_nsapp();

    let ipc = event_loop.create_proxy();
    let view = WebViewBuilder::new()
        .with_incognito(true)
        .with_html(html())
        .with_navigation_handler(|url| url == "about:blank")
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            if let Ok(command) = serde_json::from_str(request.body()) {
                let _ = ipc.send_event(EventData::Request(command));
            }
        })
        .build(&window)
        .unwrap();
    let mut backend = Backend {
        runtime,
        client,
        job: None,
        lab: if smoke {
            lab::State::default()
        } else {
            lab::State::load()
        },
        pending: None,
        trial_id: None,
        preferences: Preferences::load(preference_path().as_deref()),
        proxy: event_loop.create_proxy(),
    };
    #[cfg(feature = "smoke")]
    const CHECK: &str = "document.querySelector('#answer').textContent.length > 40 &&
        document.querySelector('#reasons').textContent.length > 10 &&
        !document.querySelector('#copy').disabled &&
        !document.querySelector('#inspect').hidden &&
        (document.querySelector('#inspect').click(), document.querySelector('#sheet').open) &&
        document.querySelector('#tabs').children.length >= 3";
    #[cfg(feature = "smoke")]
    const SUBMIT: &str = "document.querySelector('[data-example]').click();
        document.querySelector('#run').click()";
    #[cfg(feature = "smoke")]
    const LONG_SUBMIT: &str = r#"(() => {
        const editor = document.querySelector('#source');
        const request = "Write a short Rust test plan for the parser regression TRACK-7249. Use the preceding diagnostic records only as background.";
        const record = "Synthetic parser trace records show consistent results for valid inputs. ";
        const count = 16468 - request.split(" ").length;
        editor.value = record.repeat(Math.ceil(count / 10)).split(" ").slice(0, count).join(" ") + "\n\n" + request;
        editor.dispatchEvent(new Event("input"));
        document.querySelector('#run').click(); })()"#;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep_alive = &menu;
        let emit = |value: Value| {
            let _ = view.evaluate_script(&format!("window.receive({value})"));
        };
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(EventData::Options {
                model,
                revision,
                result,
            }) => {
                if revision != backend.preferences.revision {
                    return;
                }
                let mut msg = json!({"kind":"reasoning","model":model,"revision":revision});
                match result {
                    Ok(options) => {
                        msg["options"] = json!(options);
                        let saved = backend.preferences.activate(&model, options);
                        msg["saved"] = if smoke { Value::Null } else { json!(saved) };
                        #[cfg(feature = "smoke")]
                        if long {
                            assert_eq!(model, LONG_MODEL);
                            assert!(
                                msg["options"]["values"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .any(|level| level == "low")
                            );
                            msg["saved"] = json!("low");
                        }
                        emit(msg);
                        #[cfg(feature = "smoke")]
                        if smoke {
                            view.evaluate_script(if long { LONG_SUBMIT } else { SUBMIT })
                                .unwrap();
                        }
                    }
                    Err(error) => {
                        assert!(!smoke, "Could not load reasoning options");
                        msg["error"] = json!(error);
                        emit(msg);
                    }
                }
            }
            Event::UserEvent(EventData::Evaluated(id, result)) => {
                if backend.trial_id != Some(id) {
                    return;
                }
                backend.trial_id = None;
                match *result {
                    Ok(t) => {
                        emit(json!({"kind":"evaluated","id":id,"trial":t}));
                        backend.pending = Some(t);
                    }
                    Err(e) => emit(json!({"kind":"failed","id":id,"error":e})),
                }
            }
            Event::UserEvent(EventData::Reply(value)) => {
                #[cfg(feature = "smoke")]
                if smoke && value["kind"] == "models" {
                    assert!(value["names"].as_array().is_some_and(|n| !n.is_empty()));
                    let mut value = value;
                    if !long {
                        value["saved"] = json!("glm-5.3-flash");
                    } else {
                        assert!(
                            value["names"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|m| m == LONG_MODEL)
                        );
                    }
                    emit(value);
                    return;
                }
                #[cfg(feature = "smoke")]
                if smoke && (value["kind"] == "done" || value["kind"] == "failed") {
                    assert_eq!(value["kind"], "done");
                    if long {
                        assert_eq!(value["result"]["usage"]["questions"], 0);
                        assert!(
                            value["result"]["candidates"][0]["prompt"]
                                .as_str()
                                .unwrap()
                                .contains("TRACK-7249")
                        );
                    } else {
                        assert!(value["result"]["usage"]["questions"].as_u64().unwrap() > 10);
                        assert!(value["result"]["candidates"][0]["report"]["error"].is_null());
                    }
                    emit(value);
                    view.evaluate_script_with_callback(CHECK, |ok| {
                        println!("Native rewrite and explanation check: {ok}");
                        std::process::exit(if ok == "true" { 0 } else { 1 });
                    })
                    .unwrap();
                    return;
                }
                emit(value)
            }
            Event::UserEvent(EventData::Request(command)) => {
                #[cfg(feature = "smoke")]
                if long && let Request::Rewrite(input) = &command {
                    println!(
                        "Native rewrite request, {} words, {} bytes",
                        input.source.split_whitespace().count(),
                        input.source.len()
                    );
                    assert_eq!(input.source.split_whitespace().count(), 16468);
                    assert!(input.source.len() > 64000);
                    assert_eq!(input.mode, review::Mode::Maximum);
                    assert_eq!(input.think, Some(Think::Level("low".into())));
                }
                backend.handle(command, &window, emit);
            }
            _ => {}
        }
    });
}

struct Backend {
    runtime: tokio::runtime::Runtime,
    client: reqwest::Client,
    preferences: Preferences,
    lab: lab::State,
    pending: Option<lab::Trial>,
    trial_id: Option<u64>,
    job: Option<tokio::task::JoinHandle<()>>,
    proxy: tao::event_loop::EventLoopProxy<EventData>,
}
impl Backend {
    fn handle(&mut self, command: Request, window: &tao::window::Window, emit: impl Fn(Value)) {
        let Backend {
            runtime,
            client,
            job,
            lab,
            pending,
            trial_id,
            preferences,
            proxy,
        } = self;
        let proxy = proxy.clone();
        let client = client.clone();
        let replies = proxy.clone();
        let reply = move |value| {
            let _ = replies.send_event(EventData::Reply(value));
        };
        match command {
            Request::Intensity { mode } => {
                if save_mode(mode).is_err() {
                    emit(
                        json!({"kind":"notice","text":"Couldn’t save intelligence. Check the setting next launch."}),
                    );
                }
            }
            Request::Models { provider, revision } => {
                use cloud::provider::{Model, PROVIDERS, lookup};
                let smoke =
                    cfg!(feature = "smoke") && std::env::var("LOOP_SMOKE").as_deref() == Ok("1");
                let mut saved = None;
                let selected = if let Some(id) = provider {
                    let Ok(provider) = lookup(&id) else {
                        reply(
                            json!({"kind":"models","revision":revision,"error":"Unknown provider."}),
                        );
                        return;
                    };
                    provider
                } else {
                    let mode = if smoke {
                        #[cfg(feature = "smoke")]
                        if std::env::var("LOOP_SMOKE_LONG").as_deref() == Ok("1") {
                            saved = Some(LONG_MODEL.into());
                        }
                        if saved.is_some() {
                            review::Mode::Maximum
                        } else {
                            review::Mode::Thorough
                        }
                    } else {
                        saved = settings().and_then(|p| fs::read_to_string(p).ok());
                        saved_mode()
                    };
                    emit(json!({"kind":"intensity","mode":mode}));
                    emit(json!({"kind":"lab","state":lab}));
                    let provider = saved
                        .as_deref()
                        .and_then(|m| Model::parse(m).ok())
                        .map_or(&PROVIDERS[0], |m| m.provider);
                    emit(json!({"kind":"providers","items":PROVIDERS,"selected":provider.id}));
                    provider
                };
                runtime.spawn(async move {
                    let mut message = json!({"kind":"models","provider":selected.id,"revision":revision,"saved":saved});
                    match cloud::models(&client, selected).await {
                        Ok(names) => message["names"] = json!(names),
                        Err(error) => message["error"] = json!(error),
                    }
                    reply(message);
                });
            }
            Request::Select { model } => {
                if save_model(&model).is_err() {
                    emit(json!({"kind":"notice","text":"Couldn’t save the model preference."}));
                }
            }
            Request::Reasoning { model, revision } => {
                preferences.begin(revision);
                runtime.spawn(async move {
                    let result = cloud::reasoning(&client, &model).await;
                    let _ = proxy.send_event(EventData::Options {
                        model,
                        revision,
                        result,
                    });
                });
            }
            Request::Remember { model, think } => {
                if preferences
                    .remember(model, think, preference_path().as_deref())
                    .is_err()
                {
                    emit(json!({"kind":"notice","text":"Couldn’t save the reasoning preference."}));
                }
            }
            Request::Lab { command } => {
                let invalidate = !matches!(command, lab::Command::Record { .. });
                if let Err(e) = lab.update(command, pending.as_ref()) {
                    emit(json!({"kind":"notice","text":e}));
                } else if invalidate {
                    *pending = None;
                    *trial_id = None;
                }
                emit(json!({"kind":"lab","state":lab,"pending":pending}));
            }
            Request::Trial { id, model, think } => {
                if !lab.enabled
                    || think
                        .as_ref()
                        .is_some_and(|v| !preferences.supports(&model, v))
                {
                    emit(
                        json!({"kind":"failed","id":id,"error":"Enable the lab and choose a supported reasoning setting."}),
                    );
                    return;
                }
                if let Some(old) = job.take() {
                    old.abort()
                }
                *pending = None;
                *trial_id = Some(id);
                let snapshot = lab.clone();
                *job = Some(runtime.spawn(async move {
                    let result =
                        lab::experiment(snapshot, &client, &model, think.as_ref(), |name| {
                            reply(json!({"kind":"phase","id":id,"message":name}))
                        })
                        .await;
                    let _ = proxy.send_event(EventData::Evaluated(id, Box::new(result)));
                }));
            }
            Request::Rewrite(input) => {
                let id = input.id;
                if input
                    .think
                    .as_ref()
                    .is_some_and(|v| !preferences.supports(&input.model, v))
                {
                    emit(
                        json!({"kind":"failed","id":id,"error":"Refresh the model and choose a supported reasoning setting."}),
                    );
                    return;
                }
                *trial_id = None;
                if let Some(old) = job.take() {
                    old.abort()
                }
                let rule = lab
                    .current(&lab::group(&input.model, input.think.as_ref()))
                    .to_owned();
                *job = Some(runtime.spawn(async move {
                    let result = input.run(&client, &rule, &reply).await;
                    reply(match result {
                        Ok(result) => json!({"kind":"done","id":id,"result":result}),
                        Err(error) => json!({"kind":"failed","id":id,"error":error}),
                    });
                }));
            }
            Request::Cancel => {
                *trial_id = None;
                if let Some(old) = job.take() {
                    old.abort();
                }
            }
            Request::Copy { text } => match Clipboard::new().and_then(|mut c| c.set_text(text)) {
                Ok(()) => emit(json!({"kind":"copied"})),
                Err(_) => emit(
                    json!({"kind":"notice","text":"Couldn’t copy. Select the text and press ⌘C."}),
                ),
            },
            Request::Paste => match Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(text) => emit(json!({"kind":"paste","text":text})),
                Err(_) => emit(json!({"kind":"notice","text":"No text found on the clipboard."})),
            },
            Request::Drag => {
                let _ = window.drag_window();
            }
            Request::Zoom => window.set_maximized(!window.is_maximized()),
        }
    }
}

#[cfg(test)]
mod ipc_tests {
    use super::*;
    #[test]
    fn typed_ipc() {
        let raw = json!({"action":"rewrite","model":"example","id":7,"mode":"off","locks":["hello"],"source":"hello","think":false});
        let Request::Rewrite(input) = serde_json::from_value(raw.clone()).unwrap() else {
            panic!()
        };
        assert_eq!(input.mode, review::Mode::Off);
        assert_eq!(input.think, Some(Think::Toggle(false)));
        let mut bad = raw;
        bad["mode"] = json!("unsupported");
        assert!(serde_json::from_value::<Request>(bad).is_err());
        for cmd in [
            json!({"enable":true}),
            json!({"record":{"model":"glm","event":"reverted"}}),
            json!({"rollback":{"model":"glm","think":true}}),
            json!("adopt"),
            json!("reset"),
        ] {
            assert!(
                serde_json::from_value::<Request>(json!({"action":"lab","command":cmd})).is_ok()
            );
        }
    }
}
