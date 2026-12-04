//! kurashid binary: socket lifecycle and wiring. Stores, services and actions are registered
//! here as they land (docs/ROADMAP.md); the protocol machinery lives in the library.

use std::sync::Arc;

use anyhow::Context;
use kurashid::{ActionRegistry, Daemon, Hub, Intents};
use serde_json::json;
use tokio::net::UnixListener;

/// How long blocking work (a PAM conversation, a D-Bus call) may keep running after the socket is
/// closed. Past it the process exits anyway: `Runtime` drop would wait for it indefinitely.
const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    kurashid::alloc::check();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let result = rt.block_on(run());
    rt.shutdown_timeout(SHUTDOWN_GRACE);
    result
}

async fn run() -> anyhow::Result<()> {
    let path = kurashi_core::default_socket_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).with_context(|| format!("bind {}", path.display()))?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }

    let hub = Hub::new();
    hub.register(
        "daemon",
        json!({"version": env!("CARGO_PKG_VERSION"), "user": kurashid::user::document()}),
        None,
    );
    let locale = kurashid::i18n::locale_from_env();
    hub.register(
        "i18n",
        kurashid::i18n::document(&kurashid::i18n::data_dir().join("i18n"), &locale),
        None,
    );
    let mut actions = ActionRegistry::default();
    // I39: binding keys offer the registered actions (a shared table: later registrations included).
    kurashid::config::set_action_registry(actions.clone());
    // W26 (ARCHITECTURE §7): the adapter for this session — `KURASHI_COMPOSITOR`, else `NIRI_SOCKET`,
    // `HYPRLAND_INSTANCE_SIGNATURE`, `SWAYSOCK`. Without one the document stays empty rather than pretending (Shōjiki).
    kurashid::font_mix::register_actions(&mut actions);
    let compositor = kurashi_compositor::any::detect();
    match &compositor {
        Some(target) => {
            tracing::info!(adapter = target.kind.name(), path = %target.path.display(), "compositor adapter");
            let t = target.clone();
            let provider = kurashid::workspaces::WorkspacesProvider::new(move || t.spawn());
            provider.register_actions(&mut actions);
            hub.register(
                kurashid::workspaces::DOC,
                json!({"outputs": {}}),
                Some(provider),
            );
            // I284, I285: last-seen stills, while a module with previews on subscribes.
            let previews = kurashid::previews::PreviewsProvider::new(target.clone());
            previews.register_actions(&mut actions);
            hub.register(
                kurashid::previews::DOC,
                json!({"available": false, "windows": {}, "workspaces": {}}),
                Some(previews),
            );
        }
        None => {
            tracing::warn!(
                "no compositor adapter (NIRI_SOCKET, HYPRLAND_INSTANCE_SIGNATURE, SWAYSOCK unset or \
                 KURASHI_COMPOSITOR=none): svc.workspaces stays empty"
            );
            hub.register(kurashid::workspaces::DOC, json!({"outputs": {}}), None);
            hub.register(
                kurashid::previews::DOC,
                json!({"available": false, "windows": {}, "workspaces": {}}),
                None,
            );
        }
    }
    // K47 (W23-system): keyboard layouts from the compositor's stream, its one-shot actions (screenshots, screens off)
    // and the focused output for the recorder.
    let compositor_act = compositor.clone().map(adapter_act);
    let keyboard_provider = compositor.clone().map(|t| {
        let p: Arc<dyn kurashid::Provider> =
            kurashid::wiring::KeyboardProvider::new(move || t.spawn());
        p
    });
    kurashid::wiring::keyboard(
        &hub,
        &mut actions,
        keyboard_provider,
        compositor_act.clone(),
    );
    kurashid::wiring::screenshots(&mut actions, compositor_act.clone());
    // Island faces come from config once M1.5 wires it; core faces for now (K9). The charger and
    // Bluetooth faces are core transients too (island.rs); their peek lines come from the copy.
    let island = kurashid::island::IslandHost::new(
        hub.clone(),
        "main",
        kurashi_island::IslandConfig {
            faces: vec!["clock".into(), "media".into(), "notifications".into()],
            default: "clock".into(),
            // The OSD and battery faces may interrupt a manual face choice; they are transient-only.
            interruptible_by: ["volume", "brightness", "power", "battery"]
                .map(String::from)
                .into(),
            ..Default::default()
        },
        &[
            "clock",
            "media",
            "notifications",
            "volume",
            "brightness",
            "power",
            "bluetooth",
        ],
    );
    island.set_texts(kurashid::island::Texts::load(
        &kurashid::i18n::data_dir().join("i18n"),
        &locale,
    ));
    island.register_actions(&mut actions);
    register_services(&hub, &island, &mut actions);
    let mut fc_ok: Option<bool> = None;
    let config = match kurashi_config::Paths::from_xdg() {
        Some(paths) => {
            // I453: the user's palettes before the first offers and theme, so a config naming one starts in it.
            kurashid::palettes_user::reload(&paths.config_dir.join(kurashid::palettes_user::DIR));
            let store = kurashid::config::ConfigStore::open(
                hub.clone(),
                kurashi_schema::v1::registry(),
                paths,
                kurashi_config::Options {
                    bundled_profile_dirs: vec![kurashid::i18n::data_dir().join("profiles")],
                    migrations: kurashid::config::migrations(),
                },
            );
            kurashid::theme_export::register_actions(&mut actions, store.clone());
            store.register_actions(&mut actions);
            // fc-list once at startup (subprocess); fonts installed later need a restart for now.
            let fonts: Arc<dyn kurashi_theme::FontProvider + Send + Sync> =
                match kurashi_theme::FcList::query() {
                    Ok(f) => {
                        fc_ok = Some(true);
                        Arc::new(f)
                    }
                    Err(e) => {
                        fc_ok = Some(false);
                        tracing::warn!(error = %e, "fc-list unavailable; font chains unresolved");
                        Arc::new(kurashi_theme::FakeFonts::new(&[]))
                    }
                };
            kurashid::theme::register(&hub, &store, fonts.clone());
            kurashid::palettes_user::register_actions(&mut actions, &hub, &store, fonts);
            kurashid::keys::register(&hub, &store, compositor.as_ref().map(|t| t.kind));
            // W53.0b (K80, I317): the style's pointer (a niri include, as the keys); its decoration is a mod since W108.
            kurashid::cursor::register(&hub, &store, compositor.as_ref().map(|t| t.kind));
            Some(store)
        }
        None => {
            tracing::error!("no XDG config dir: running without config (defaults only)");
            None
        }
    };
    // Kept alive for the daemon's lifetime.
    let _watcher = config.clone().and_then(|c| {
        kurashid::config::watch(c)
            .map_err(|e| tracing::warn!(error = %e, "config watcher unavailable"))
            .ok()
    });
    // Facts we know synchronously; bus/notification facts are filled in by the tasks that
    // actually connect (Shōjiki: n/a until then, never a guessed ok).
    let facts = kurashid::doctor::SharedFacts::from(kurashid::doctor::DoctorFacts {
        compositor_socket: Some(compositor.as_ref().is_some_and(|t| t.reachable())),
        compositor_adapter: compositor.as_ref().map(|t| t.describe()),
        fc_list_worked: fc_ok,
        data_dir_found: Some(kurashid::i18n::data_dir().join("i18n").is_dir()),
        ..Default::default()
    });
    // I133: covers at a web address are fetched only while `media.fetch_covers` is on.
    if let Some(store) = config.clone() {
        let follow = |c: &kurashid::config::ConfigStore| {
            kurashi_services::media::art::allow_fetch(
                c.get("media.fetch_covers", None)
                    .is_none_or(|p| p.value != false),
            );
        };
        follow(&store);
        store.on_change(follow);
    }
    // Compositor capabilities (blur, session lock, …) → `forced:capability` pins (M2.3).
    if let Some(store) = config.clone() {
        let hub = hub.clone();
        tokio::task::spawn_blocking(move || kurashid::capabilities::probe_and_apply(&store, &hub));
    }
    kurashid::clock::register(
        &hub,
        kurashid::clock::weekdays(&kurashid::i18n::load_locale(
            &kurashid::i18n::data_dir().join("i18n"),
            &locale,
        )),
    );
    kurashid::wiring::ui(&hub, &mut actions);
    // W53.0b (K80): the open card's title bar buttons (runtime.ui.title) and `ui.title {button}`.
    kurashid::title::register(&hub, config.clone(), &mut actions);
    // W53.0b (K80): the style's sound cues, off by default (nothing watches or plays while off).
    kurashid::sound::register(&hub, config.clone(), &mut actions);
    kurashid::wiring::notifications_with_facts(
        &hub,
        &mut actions,
        config.as_deref(),
        kurashid::xdg_dir("cache").join("notify-img"),
        Some(island.clone()),
        facts.clone(),
    );
    kurashid::wiring::session(&mut actions, facts.clone());
    let mut intents = Intents::default();
    kurashid::wiring::audio(&hub, &mut actions, &mut intents, Some(island.clone()));
    kurashid::wiring::brightness(&hub, &mut actions, &mut intents, Some(island.clone()));
    let lock_marker = kurashi_core::default_socket_path().with_file_name("locked");
    let lock = kurashid::wiring::lock(&hub, &mut actions, &mut intents, lock_marker, facts.clone());
    // W53.0b (K80): the lock face in effect, Caps Lock and the fingerprint reader, laid over runtime.lock.
    let _lock_extras = kurashid::lock::register(&hub, config.clone(), &mut intents);
    // K47 (W23-system): idle policy, night light, screen recorder.
    kurashid::wiring::idle(
        &hub,
        &mut actions,
        config.clone(),
        kurashid::wiring::IdleDeps {
            act: compositor_act.clone(),
            backlight_dir: kurashi_services::brightness::DEFAULT_DIR.into(),
            system: kurashid::services::Bus::System.connect(),
        },
    );
    kurashid::location::wire(&hub, config.as_ref());
    // W108 (I608): the Lightweight mode's automatic hold (`lightweight.auto = battery` follows svc.power only then).
    if let Some(store) = config.clone() {
        kurashid::lightweight::register(&tokio::runtime::Handle::current(), &hub, &store);
        // K180: the rules the settings make, for a mod that lists automations.
        kurashid::automatic::register(&hub, &store);
    }
    // W103: what the frame and bars show of the mods (svc.ambient), before the mods that claim it.
    kurashid::ambient::register(&hub);
    kurashid::wiring::nightlight(&hub, &mut actions, config.clone());
    kurashid::wiring::recorder(
        &hub,
        &mut actions,
        config.clone(),
        compositor.clone().map(adapter_focused_output),
    );
    kurashid::wiring::spectrum(&hub);
    kurashid::wiring::pointer(&hub);
    // K66 (row 103): the quick card's service documents say when a forced key holds their switch.
    if let Some(store) = config.as_deref() {
        kurashid::wiring::forced_services(&hub, store);
    }
    // Island faces/default/ttl follow config; input-slot bindings resolved daemon-side (M5.11).
    // I527: the OSD's settings and its document.
    hub.register(kurashid::osd::DOC, json!({}), None);
    let bindings = config.clone().map(|store| {
        let h = island.clone();
        store.on_change(move |c| h.apply_config(c));
        island.apply_config(&store);
        let oh = hub.clone();
        store.on_change(move |c| oh.osd.apply_config(c));
        hub.osd.apply_config(&store);
        let b = kurashid::bindings::Bindings::new(&hub, store);
        b.register_actions(&mut actions);
        b
    });
    // The charger and Bluetooth edges need their services running: the island holds them from here,
    // after the config was applied, so `island.main.system_events = false` never starts them (K65).
    island.follow_core();
    let mut daemon = Daemon::new(hub, actions, intents);
    // Before the launcher: its query reads the config store from the daemon (`launcher.web_search`,
    // `theme.icon_theme`), which was not there yet when it was set after (W37).
    daemon.config = config.clone();
    kurashid::wiring::launcher(&mut daemon, config.as_deref(), kurashid::xdg_dir("state"));
    kurashid::doctor::register(&mut daemon, facts);
    // The mods start once every core document and action is registered: a mod's `uses` (svc.idle, runtime.lock,
    // svc.nightlight, nightlight.toggle, launcher.open …) is checked at its enable, and one registered later read as
    // missing (K168; session 38: the launcher's actions came after the mods, so a voice mod enabled in the config never
    // started).
    kurashid::wiring::mods_native(
        &daemon.hub,
        &mut daemon.actions,
        vec![
            kurashid::i18n::data_dir().join("mods"),
            kurashid::xdg_dir("data").join("mods"),
        ],
        config.clone(),
        kurashid::native::linked(),
        Some(island.clone()),
    );
    // K179: each enabled mod's bar widget is an entry of its own, added once when the mod is switched on.
    if let Some(store) = config.clone() {
        kurashid::mod_widgets::follow(
            daemon.hub.clone(),
            store,
            kurashid::mod_widgets::record_path(),
        );
    }
    daemon.caps = vec!["undo".into(), "profiles".into(), "island".into()];
    let daemon = Arc::new(daemon);
    if let Some(b) = &bindings {
        b.attach(&daemon);
    }
    tracing::info!(socket = %path.display(), instance = %daemon.instance, "kurashid listening");

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let shutdown = async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    };
    kurashid::server::serve(listener, daemon, shutdown).await;
    // K38: the mods' host processes end with the daemon (MODS.md "Host processes").
    kurashid::native::hosts::shutdown_all().await;
    // A conversation still waiting for a prompt would otherwise pin its blocking thread.
    lock.cancel();
    let _ = std::fs::remove_file(&path);
    tracing::info!("kurashid stopped");
    Ok(())
}

/// [`kurashid::wiring::CompositorAct`] over the chosen adapter (W26; niri's is `wiring::niri_act`).
fn adapter_act(target: kurashi_compositor::any::Target) -> kurashid::wiring::CompositorAct {
    Arc::new(move |a| {
        let t = target.clone();
        Box::pin(async move { t.act(&a).await.map_err(|e| e.to_string()) })
    })
}

/// [`kurashid::wiring::FocusedOutputFn`] over the chosen adapter.
fn adapter_focused_output(
    target: kurashi_compositor::any::Target,
) -> kurashid::wiring::FocusedOutputFn {
    Arc::new(move || {
        let t = target.clone();
        Box::pin(async move { t.focused_output().await.ok().flatten() })
    })
}

/// D-Bus services as refcounted documents (ARCHITECTURE §1, rule 5). Media also feeds the Island.
fn register_services(
    hub: &Arc<Hub>,
    island: &Arc<kurashid::island::IslandHost>,
    actions: &mut ActionRegistry,
) {
    use kurashi_services::session;
    use kurashid::services::{Bus, ServiceProvider};

    kurashid::wiring::media(hub, actions, Some(island.clone()));
    kurashid::wiring::power(hub, actions, Some(island.clone()));
    let session = Arc::new(ServiceProvider::new(
        "svc.session",
        Bus::System,
        session::start,
    ));
    hub.register("svc.session", json!({"available": false}), Some(session));
    kurashid::wiring::network(hub, actions);
    kurashid::wiring::tray(hub, actions);
    kurashid::wiring::bluetooth(hub, actions, Some(island.clone()));
}
