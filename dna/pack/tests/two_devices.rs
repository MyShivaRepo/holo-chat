//! Plusieurs conducteurs sur ce Mac jouent les appareils, avec la hApp livrée et
//! le même moteur que l'application (réseau réel : une connexion est nécessaire).
use holochain::conductor::api::{AppRequest, AppResponse};
use holochain::prelude::*;
use holochain_conductor_runtime::{Runtime, RuntimeConfig, RuntimeNetworkConfig};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const APP_ID: &str = "holo-chat";

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
struct ChatMessage {
    author: AgentPubKey,
    sent_at: Timestamp,
    text: String,
}

struct Device {
    runtime: Runtime,
    cell_id: CellId,
    _dir: tempfile::TempDir,
}

impl Device {
    /// Démarre un appareil et ouvre la conversation désignée par `secret`.
    async fn join(secret: &str) -> Self {
        let happ = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/holo-chat.happ"))
            .expect("lancer `npm run build:happ` avant les tests");
        let dir = tempfile::tempdir().unwrap();
        let passphrase = Arc::new(Mutex::new(sodoken::LockedArray::from(Vec::new())));
        let runtime = Runtime::new(
            passphrase,
            RuntimeConfig {
                data_root_path: dir.path().into(),
                network: RuntimeNetworkConfig::default(),
            },
        )
        .await
        .unwrap();
        runtime
            .install_app(InstallAppPayload {
                source: AppBundleSource::Bytes(happ.into()),
                agent_key: None,
                installed_app_id: Some(APP_ID.into()),
                network_seed: None,
                roles_settings: None,
                ignore_genesis_failure: false,
                restore_from_dht: false,
            })
            .await
            .unwrap();
        runtime.enable_app(APP_ID.into()).await.unwrap();
        let request = AppRequest::CreateCloneCell(Box::new(CreateCloneCellPayload {
            role_name: "chat".into(),
            modifiers: DnaModifiersOpt::none().with_network_seed(secret.to_string()),
            membrane_proof: None,
            name: None,
            init_properties: None,
        }));
        let response = runtime.handle_app_request(APP_ID.into(), request).await.unwrap();
        let AppResponse::CloneCellCreated(clone) = response else {
            panic!("clone non créé : {response:?}");
        };
        Device {
            runtime,
            cell_id: clone.cell_id,
            _dir: dir,
        }
    }

    /// Appel de zome signé, comme le fait la webview.
    async fn call(&self, fn_name: &str, payload: ExternIO) -> AppResponse {
        let nonce = Timestamp::now().as_micros().to_le_bytes();
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&nonce);
        let signed = self
            .runtime
            .sign_zome_call(ZomeCallParams {
                provenance: self.cell_id.agent_pubkey().clone(),
                cell_id: self.cell_id.clone(),
                zome_name: "chat".into(),
                fn_name: fn_name.into(),
                cap_secret: None,
                payload,
                nonce: Nonce256Bits::from(bytes),
                expires_at: Timestamp(Timestamp::now().as_micros() + 60_000_000),
            })
            .await
            .unwrap();
        self.runtime
            .handle_app_request(APP_ID.into(), AppRequest::CallZome(Box::new(signed)))
            .await
            .unwrap()
    }

    /// `true` si le message a été accepté.
    async fn send(&self, text: &str) -> bool {
        let payload = ExternIO::encode(text).unwrap();
        matches!(self.call("send_message", payload).await, AppResponse::ZomeCalled(_))
    }

    /// Textes connus ; `None` si le réseau n'est pas encore prêt.
    async fn messages(&self) -> Option<Vec<String>> {
        let payload = ExternIO::encode(()).unwrap();
        let AppResponse::ZomeCalled(io) = self.call("get_messages", payload).await else {
            return None;
        };
        let all: Vec<ChatMessage> = io.decode().unwrap();
        Some(all.into_iter().map(|m| m.text).collect())
    }

    async fn wait_for(&self, expected: &[&str]) {
        let mut seen = None;
        for _ in 0..180 {
            seen = self.messages().await;
            if seen.as_ref().is_some_and(|s| s == expected) {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        panic!("attendu {expected:?}, reçu {seen:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_exchange_messages_and_a_stranger_sees_nothing() {
    // Secret propre à cette exécution, pour ne pas croiser d'anciens tests.
    let secret = format!("test-{}", Timestamp::now().as_micros());
    let a = Device::join(&secret).await;
    let b = Device::join(&secret).await;
    let stranger = Device::join(&format!("{secret}-autre")).await;

    assert!(a.send("bonjour").await);
    b.wait_for(&["bonjour"]).await;

    assert!(b.send("salut").await);
    a.wait_for(&["bonjour", "salut"]).await;

    stranger.wait_for(&[]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn empty_and_oversized_messages_are_refused() {
    let device = Device::join(&format!("seul-{}", Timestamp::now().as_micros())).await;
    for text in ["   ".to_string(), "x".repeat(4001)] {
        assert!(!device.send(&text).await);
    }
    device.wait_for(&[]).await;
}

/// Un appareil qui arrive après coup reçoit l'historique d'un autre détenteur,
/// même si l'auteur des messages est éteint.
#[tokio::test(flavor = "multi_thread")]
async fn a_late_device_receives_history_even_if_the_author_is_gone() {
    let secret = format!("tardif-{}", Timestamp::now().as_micros());
    let author = Device::join(&secret).await;
    let holder = Device::join(&secret).await;

    assert!(author.send("avant ton arrivée").await);
    holder.wait_for(&["avant ton arrivée"]).await;
    author.runtime.stop().await.unwrap();

    let late = Device::join(&secret).await;
    late.wait_for(&["avant ton arrivée"]).await;
}
