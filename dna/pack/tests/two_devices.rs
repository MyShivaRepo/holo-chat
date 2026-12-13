//! Plusieurs conducteurs sur ce Mac jouent les appareils, avec la hApp livrée et
//! le même moteur que l'application (réseau réel : une connexion est nécessaire).
use holochain::conductor::api::{AppRequest, AppResponse};
use holochain::prelude::*;
use holochain_conductor_runtime::{Runtime, RuntimeConfig, RuntimeNetworkConfig};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const APP_ID: &str = "holo-chat";

/// Comme l'app : lecture locale, avec une interrogation du réseau de temps en temps.
fn network_turn() -> bool {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 15 == 14
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
struct ChatMessage {
    author: AgentPubKey,
    sent_at: Timestamp,
    text: String,
}

async fn clone(runtime: &Runtime, role: &str, secret: &str) -> CellId {
    let request = AppRequest::CreateCloneCell(Box::new(CreateCloneCellPayload {
        role_name: role.into(),
        modifiers: DnaModifiersOpt::none().with_network_seed(secret.to_string()),
        membrane_proof: None,
        name: None,
        init_properties: None,
    }));
    let response = runtime.handle_app_request(APP_ID.into(), request).await.unwrap();
    let AppResponse::CloneCellCreated(clone) = response else {
        panic!("clone non créé : {response:?}");
    };
    clone.cell_id
}

struct Device {
    runtime: Runtime,
    cell_id: CellId,
    _dir: tempfile::TempDir,
}

impl Device {
    /// Démarre un appareil, installe la hApp et ouvre la conversation `secret`.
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
        let cell_id = clone(&runtime, "chat", secret).await;
        Device {
            runtime,
            cell_id,
            _dir: dir,
        }
    }

    /// Ouvre un autre espace (conversation ou espace privé) sur le même appareil.
    async fn open(&self, role: &str, secret: &str) -> CellId {
        clone(&self.runtime, role, secret).await
    }

    fn agent(&self) -> AgentPubKey {
        self.cell_id.agent_pubkey().clone()
    }

    /// Appel de zome signé, comme le fait la webview.
    async fn call_cell(&self, cell_id: &CellId, zome: &str, fn_name: &str, payload: ExternIO) -> AppResponse {
        let nonce = Timestamp::now().as_micros().to_le_bytes();
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&nonce);
        let signed = self
            .runtime
            .sign_zome_call(ZomeCallParams {
                provenance: cell_id.agent_pubkey().clone(),
                cell_id: cell_id.clone(),
                zome_name: zome.into(),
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

    async fn call(&self, fn_name: &str, payload: ExternIO) -> AppResponse {
        self.call_cell(&self.cell_id, "chat", fn_name, payload).await
    }

    /// Appel à l'espace privé ; `None` si le réseau n'est pas encore prêt.
    async fn me<I, O>(&self, space: &CellId, fn_name: &str, payload: I) -> Option<O>
    where
        I: serde::Serialize + std::fmt::Debug,
        O: serde::de::DeserializeOwned + std::fmt::Debug,
    {
        let payload = ExternIO::encode(payload).unwrap();
        match self.call_cell(space, "me", fn_name, payload).await {
            AppResponse::ZomeCalled(io) => Some(io.decode().unwrap()),
            _ => None,
        }
    }

    /// `true` si le message a été accepté.
    async fn send(&self, text: &str) -> bool {
        let payload = ExternIO::encode(text).unwrap();
        matches!(self.call("send_message", payload).await, AppResponse::ZomeCalled(_))
    }

    /// Textes connus ; `None` si le réseau n'est pas encore prêt.
    async fn messages(&self) -> Option<Vec<String>> {
        let payload = ExternIO::encode(network_turn()).unwrap();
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

#[derive(Debug, serde::Deserialize)]
struct MyDevice {
    agent: AgentPubKey,
    name: String,
    removed: bool,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
struct Removal {
    kind: String,
    id: String,
    up_to: Timestamp,
}

#[derive(Debug, serde::Serialize)]
struct ReadMark {
    secret: String,
    up_to: Timestamp,
}

#[derive(Debug, serde::Deserialize, PartialEq)]
struct Participant {
    agent: AgentPubKey,
    name: String,
}

/// Interroge jusqu'à obtenir une valeur qui convient.
macro_rules! eventually {
    ($what:expr, $value:expr, $ok:expr) => {{
        let mut last = None;
        let mut found = false;
        for _ in 0..180 {
            last = $value;
            if last.as_ref().is_some_and($ok) {
                found = true;
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        assert!(found, "{} : reçu {last:?}", $what);
        last.unwrap()
    }};
}

#[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
struct Contact {
    secret: String,
    label: String,
}

fn contact(secret: &str, label: &str) -> Contact {
    Contact {
        secret: secret.into(),
        label: label.into(),
    }
}

/// B2 et B4 : le Mac, associé par l'iPhone, retrouve les appareils, les contacts et
/// leurs labels, ce qui a été lu, et reconnaît les messages de l'iPhone.
#[tokio::test(flavor = "multi_thread")]
async fn my_devices_share_contacts_and_read_marks() {
    let run = Timestamp::now().as_micros();
    let (mine, talk) = (format!("moi-{run}"), format!("avec-b-{run}"));

    let iphone = Device::join(&talk).await;
    assert!(iphone.send("depuis mon iPhone").await);
    let iphone_space = iphone.open("me", &mine).await;
    let _: () = iphone.me(&iphone_space, "add_device", "iPhone").await.unwrap();
    let _: () = iphone.me(&iphone_space, "add_contact", contact(&talk, "New contact")).await.unwrap();
    let _: () = iphone.me(&iphone_space, "rename_contact", contact(&talk, "Alice")).await.unwrap();
    // Ajouter à nouveau ne doit pas écraser le label choisi.
    let _: () = iphone.me(&iphone_space, "add_contact", contact(&talk, "New contact")).await.unwrap();

    // Le Mac affiche un code provisoire, l'iPhone le lit et lui désigne son espace.
    let invite = format!("invitation-{run}");
    let mac = Device::join(&format!("brouillon-{run}")).await;
    let mac_invite = mac.open("me", &invite).await;
    let iphone_invite = iphone.open("me", &invite).await;
    let _: () = iphone.me(&iphone_invite, "offer_space", &mine).await.unwrap();
    let offered = eventually!(
        "espace proposé au Mac",
        mac.me::<_, Option<String>>(&mac_invite, "get_space_offer", network_turn()).await.flatten(),
        |_| true
    );
    assert_eq!(offered, mine);

    let mac_space = mac.open("me", &offered).await;
    let _: () = mac.me(&mac_space, "add_device", "Mac").await.unwrap();
    eventually!(
        "contacts vus par le Mac",
        mac.me::<_, Vec<Contact>>(&mac_space, "get_contacts", network_turn()).await,
        |c| *c == vec![contact(&talk, "Alice")]
    );
    let devices = eventually!(
        "appareils vus par le Mac",
        mac.me::<_, Vec<MyDevice>>(&mac_space, "get_devices", network_turn()).await,
        |d| d.len() == 2
    );
    let iphone_entry = devices.iter().find(|d| d.name == "iPhone").unwrap();
    assert_eq!(iphone_entry.agent, iphone.agent());

    // Le Mac rejoint la conversation et reçoit l'historique.
    let mac_talk = mac.open("chat", &talk).await;
    eventually!(
        "historique sur le Mac",
        match mac.call_cell(&mac_talk, "chat", "get_messages", ExternIO::encode(network_turn()).unwrap()).await {
            AppResponse::ZomeCalled(io) => Some(io.decode::<Vec<ChatMessage>>().unwrap()),
            _ => None,
        },
        |m| m.len() == 1 && m[0].author == iphone.agent()
    );

    // Le nom d'utilisateur est commun à mes appareils : le dernier l'emporte.
    let _: () = iphone.me(&iphone_space, "set_profile", "Bern").await.unwrap();
    let _: () = iphone.me(&iphone_space, "set_profile", "Bernard").await.unwrap();
    eventually!(
        "nom vu par le Mac",
        mac.me::<_, Option<String>>(&mac_space, "get_profile", network_turn()).await.flatten(),
        |name| name == "Bernard"
    );

    // Ce qui est lu sur un appareil l'est sur l'autre ; la date ne recule pas.
    for up_to in [2_000, 1_000] {
        let mark = ReadMark { secret: talk.clone(), up_to: Timestamp(up_to) };
        let _: () = mac.me(&mac_space, "mark_read", mark).await.unwrap();
    }
    eventually!(
        "lecture vue par l'iPhone",
        iphone
            .me::<_, std::collections::BTreeMap<String, Timestamp>>(&iphone_space, "get_read_marks", network_turn())
            .await,
        |marks| marks.get(&talk) == Some(&Timestamp(2_000))
    );

    // Un troisième appareil rejoint le même espace : il voit les deux autres.
    let ipad = Device::join(&format!("ipad-{run}")).await;
    let ipad_space = ipad.open("me", &mine).await;
    let _: () = ipad.me(&ipad_space, "add_device", "iPad").await.unwrap();
    eventually!(
        "trois appareils vus par l'iPad",
        ipad.me::<_, Vec<MyDevice>>(&ipad_space, "get_devices", network_turn()).await,
        |d| d.len() == 3
    );
    eventually!(
        "l'iPad vu par l'iPhone",
        iphone.me::<_, Vec<MyDevice>>(&iphone_space, "get_devices", network_turn()).await,
        |d| d.len() == 3
    );

    // Sans le secret personnel, on ne voit rien de tout cela.
    let stranger = Device::join(&format!("etranger-{run}")).await;
    let stranger_space = stranger.open("me", &format!("autre-{run}")).await;
    let seen: Option<Vec<Contact>> = stranger.me(&stranger_space, "get_contacts", network_turn()).await;
    assert!(seen.unwrap_or_default().is_empty());
}

/// B5 : ce que je supprime sur un appareil disparaît sur les autres ; un appareil
/// retiré l'apprend, et redevient actif s'il est réassocié.
#[tokio::test(flavor = "multi_thread")]
async fn removals_reach_my_other_devices() {
    let run = Timestamp::now().as_micros();
    let mine = format!("menage-{run}");
    let phone = Device::join(&format!("tel-{run}")).await;
    let mac = Device::join(&format!("ordi-{run}")).await;
    let phone_space = phone.open("me", &mine).await;
    let mac_space = mac.open("me", &mine).await;
    let _: () = phone.me(&phone_space, "add_device", "iPhone").await.unwrap();
    let _: () = mac.me(&mac_space, "add_device", "Mac").await.unwrap();
    for secret in ["garde", "jette"] {
        let _: () = phone.me(&phone_space, "add_contact", contact(secret, secret)).await.unwrap();
    }
    eventually!(
        "deux appareils vus par l'iPhone",
        phone.me::<_, Vec<MyDevice>>(&phone_space, "get_devices", network_turn()).await,
        |d| d.len() == 2
    );

    let removal = |kind: &str, id: String| Removal { kind: kind.into(), id, up_to: Timestamp(5) };
    for (kind, id) in [
        ("Contact", "jette".to_string()),
        ("Conversation", "garde".to_string()),
        ("Message", "uhCkk-message".to_string()),
        ("Device", mac.agent().to_string()),
    ] {
        let _: () = phone.me(&phone_space, "remove", removal(kind, id)).await.unwrap();
    }
    // Ajouter à nouveau un contact supprimé ne le fait pas revenir.
    let _: () = phone.me(&phone_space, "add_contact", contact("jette", "retour")).await.unwrap();

    eventually!(
        "suppressions vues par le Mac",
        mac.me::<_, Vec<Removal>>(&mac_space, "get_removals", network_turn()).await,
        |r| r.len() == 4
    );
    eventually!(
        "contacts restants sur le Mac",
        mac.me::<_, Vec<Contact>>(&mac_space, "get_contacts", network_turn()).await,
        |c| *c == vec![contact("garde", "garde")]
    );
    eventually!(
        "le Mac se voit retiré",
        mac.me::<_, Vec<MyDevice>>(&mac_space, "get_devices", network_turn()).await,
        |d| d.iter().any(|d| d.agent == mac.agent() && d.removed)
            && d.iter().any(|d| d.agent == phone.agent() && !d.removed)
    );

    // Réassocié : il s'inscrit à nouveau.
    let _: () = mac.me(&mac_space, "add_device", "Mac").await.unwrap();
    eventually!(
        "le Mac de nouveau actif",
        phone.me::<_, Vec<MyDevice>>(&phone_space, "get_devices", network_turn()).await,
        |d| d.len() == 2 && d.iter().all(|d| !d.removed)
    );
}

/// B3 : celui qui a affiché son code voit que l'autre a rejoint.
#[tokio::test(flavor = "multi_thread")]
async fn the_one_who_shows_the_code_sees_the_contact_join() {
    let secret = format!("contact-{}", Timestamp::now().as_micros());
    let shower = Device::join(&secret).await;
    let scanner = Device::join(&secret).await;
    for name in ["Bo", "Bob", "Bob"] {
        let joined = scanner.call("join", ExternIO::encode(name).unwrap()).await;
        assert!(matches!(joined, AppResponse::ZomeCalled(_)));
    }
    eventually!(
        "membres vus par celui qui a affiché le code",
        match shower.call("get_members", ExternIO::encode(network_turn()).unwrap()).await {
            AppResponse::ZomeCalled(io) => Some(io.decode::<Vec<Participant>>().unwrap()),
            _ => None,
        },
        |m| *m == vec![Participant { agent: scanner.agent(), name: "Bob".into() }]
    );
}
