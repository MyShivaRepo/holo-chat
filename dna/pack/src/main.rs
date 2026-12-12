//! Assemble les zomes compilées en `app/holo-chat.happ` (rôles `chat` et `me`).
use holochain_types::prelude::*;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wasm = root.join("dna/zomes/target/wasm32-unknown-unknown/release");
    let read = |name: &str| {
        std::fs::read(wasm.join(name))
            .unwrap_or_else(|e| panic!("{name} introuvable ({e}) : lancer `npm run build:happ`"))
    };

    // Une DNA : une zome d'intégrité et une zome de coordination.
    let dna = |dna_name: &str, integrity: &str, coordinator: &str| {
        let zome = |name: &str, dependencies| ZomeManifest {
            name: name.into(),
            hash: None,
            path: format!("{name}.wasm"),
            dependencies,
        };
        let manifest = DnaManifest::current(
            dna_name.into(),
            None,
            None,
            vec![zome(integrity, None)],
            vec![zome(
                coordinator,
                Some(vec![ZomeDependency {
                    name: integrity.into(),
                }]),
            )],
        );
        let wasms = [integrity, coordinator]
            .map(|name| (format!("{name}.wasm"), read(&format!("{name}.wasm")).into()));
        DnaBundle::new(manifest.try_into().unwrap(), wasms.to_vec()).unwrap()
    };

    // Les conversations et l'espace privé sont des clones. La cellule de base reste
    // vide : Holochain 0.7.2 ne sait pas décrire une app sans elle (`CloneOnly` panique).
    let role = |name: &str, clone_limit: u32| AppRoleManifest {
        name: name.into(),
        dna: AppRoleDnaManifest {
            path: Some(format!("{name}.dna")),
            modifiers: DnaModifiersOpt::none(),
            installed_hash: None,
            clone_limit,
        },
        provisioning: Some(CellProvisioning::Create { deferred: false }),
    };
    let manifest = AppManifestCurrentBuilder::default()
        .name("holo-chat".into())
        .description(None)
        .roles(vec![role("chat", 100), role("me", 100)])
        .build()
        .unwrap()
        .into();
    let dnas = [
        ("chat.dna".to_string(), dna("holo-chat", "chat_integrity", "chat")),
        ("me.dna".to_string(), dna("holo-chat-me", "me_integrity", "me")),
    ];
    let happ = AppBundle::new(manifest, dnas)
        .unwrap()
        .pack()
        .unwrap();

    std::fs::write(root.join("app/holo-chat.happ"), &happ).unwrap();
    println!("app/holo-chat.happ : {} octets", happ.len());
}
