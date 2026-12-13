//! holo-chat : conducteur Holochain embarqué dans l'application.

use std::error::Error;
use std::path::PathBuf;

use holochain::prelude::{AppBundleSource, InstallAppPayload};
use tauri::{AppHandle, Listener, Manager};
use tauri_plugin_holochain::{
    vec_to_locked, HolochainExt, HolochainPluginConfig, NetworkConfig, WindowOptions, EVENT_READY,
    EVENT_SETUP_FAILED,
};

// Changer cet identifiant réinstalle la hApp sur les appareils existants.
const APP_ID: &str = "holo-chat-6";
const HAPP_BUNDLE: &[u8] = include_bytes!("../../holo-chat.happ");

/// Répertoire persistant des données Holochain.
fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .expect("no app data dir on this platform")
        .join("holochain")
}

/// iOS changes the app container path on reinstall, but lair
/// stores absolute paths in its config. Point them at the current directory,
/// keeping the same keys (otherwise: `Lair NotFound`).
fn relocate_keystore(dir: &std::path::Path) {
    let config = dir.join("lair-keystore-config.yaml");
    let Ok(text) = std::fs::read_to_string(&config) else {
        return;
    };
    let Some(old) = text
        .lines()
        .find_map(|l| l.strip_prefix("storeFile: ")?.strip_suffix("/store_file"))
    else {
        return;
    };
    let new = dir.display().to_string();
    if old == new {
        return;
    }
    let encode = |p: &str| p.replace(' ', "%20");
    let fixed = text.replace(old, &new).replace(&encode(old), &encode(&new));
    match std::fs::write(&config, fixed) {
        Ok(()) => log::info!("keystore paths moved to the current container"),
        Err(e) => log::error!("could not relocate keystore config: {e}"),
    }
}

/// Called back by the webview UI so its `@holochain/client` results are visible
/// in stdout even when running headless (no display).
#[tauri::command]
fn report(step: String, ok: bool, detail: String) {
    if ok {
        log::info!("[ui] {step}: OK — {detail}");
    } else {
        log::error!("[ui] {step}: FAIL — {detail}");
    }
}

/// iOS et macOS limitent par défaut à 256 fichiers ouverts, trop peu pour un
/// conducteur : chaque conversation a ses propres bases de données.
#[cfg(unix)]
fn raise_open_files_limit() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` est une structure valide, lue puis réécrite par le système.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
            limit.rlim_cur = limit.rlim_max.min(8192);
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// Les appareils mobiles lisent les QR codes en natif ; le Mac le fait dans la
/// page, avec sa webcam.
#[tauri::command]
fn can_scan() -> bool {
    cfg!(mobile)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(unix)]
    raise_open_files_limit();

    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::default()
                // Assez grand pour que les avertissements réseau ne chassent pas nos lignes.
                .max_file_size(2_000_000)
                .level(log::LevelFilter::Warn)
                .level_for("holo_chat_lib", log::LevelFilter::Info)
                .build(),
        )
        // Liens des messages : ouverts dans le navigateur de l'appareil.
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![report, can_scan])
        .setup(|app| {
            // Lecture des QR codes par la caméra (mobile uniquement).
            #[cfg(mobile)]
            app.handle().plugin(tauri_plugin_barcode_scanner::init())?;

            let handle = app.handle().clone();

            app.handle().listen(EVENT_SETUP_FAILED, |event| {
                log::error!("holochain setup failed: {}", event.payload());
            });

            app.handle().listen(EVENT_READY, move |_| {
                log::info!("holochain conductor ready; installing app + opening window");
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = open_main_window(handle).await {
                        log::error!("failed to open main window: {e}");
                    }
                });
            });

            // Registered here (not on the builder) because the mobile data dir
            // comes from the app's path resolver, which needs a live handle.
            let holochain_data_dir = data_dir(app.handle());
            relocate_keystore(&holochain_data_dir);
            app.handle().plugin(tauri_plugin_holochain::init(
                vec_to_locked(vec![]),
                HolochainPluginConfig::new(holochain_data_dir, network_config()),
            ))?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Holochain ne rattrape les messages manqués que toutes les 2 à 5 minutes par
/// défaut : trop lent pour une conversation.
fn network_config() -> NetworkConfig {
    NetworkConfig {
        advanced: Some(serde_json::json!({
            "k2Gossip": {
                "initiateIntervalMs": 15_000,
                "initiateJitterMs": 3_000,
                "minInitiateIntervalMs": 15_000
            }
        })),
        ..NetworkConfig::default()
    }
}

async fn open_main_window(handle: AppHandle) -> Result<(), Box<dyn Error>> {
    let plugin = handle.holochain()?;

    let runtime = plugin.runtime();

    // Les hApps de versions précédentes restent sur disque mais ne doivent plus
    // tourner : leurs cellules consomment fichiers et réseau.
    for app in runtime.list_apps().await? {
        if app.installed_app_id != APP_ID {
            runtime.disable_app(app.installed_app_id).await?;
        }
    }

    // Install and enable the chat hApp on first run only. An app that is
    // already installed is left in whatever state it is in, so one a user
    // disabled stays disabled.
    if !runtime.is_app_installed(APP_ID.into()).await? {
        runtime
            .install_app(InstallAppPayload {
                source: AppBundleSource::Bytes(HAPP_BUNDLE.to_vec().into()),
                agent_key: None,
                installed_app_id: Some(APP_ID.into()),
                network_seed: None,
                roles_settings: None,
                ignore_genesis_failure: false,
                restore_from_dht: false,
            })
            .await?;
        runtime.enable_app(APP_ID.into()).await?;
    }

    // Open a window bound to the app. The plugin injects `__HC_TAURI_HOLOCHAIN__`
    // and serves the App API and zome-call signing over Tauri IPC.
    plugin
        .main_window_builder(
            "main",
            Some(APP_ID.to_string()),
            WindowOptions {
                title: Some("holo-chat".into()),
                ..Default::default()
            },
        )
        .await?
        .build()?;

    log::info!("main window opened");
    Ok(())
}
