//! Assemble les deux zomes compilées en `app/holo-chat.happ`.
use holochain_types::prelude::*;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wasm = root.join("dna/zomes/target/wasm32-unknown-unknown/release");
    let read = |name: &str| {
        std::fs::read(wasm.join(name))
            .unwrap_or_else(|e| panic!("{name} introuvable ({e}) : lancer `npm run build:happ`"))
    };

    let zome = |name: &str, file: &str, dependencies| ZomeManifest {
        name: name.into(),
        hash: None,
        path: file.into(),
        dependencies,
    };
    let dna_manifest = DnaManifest::current(
        "holo-chat".into(),
        None,
        None,
        vec![zome("chat_integrity", "chat_integrity.wasm", None)],
        vec![zome(
            "chat",
            "chat.wasm",
            Some(vec![ZomeDependency {
                name: "chat_integrity".into(),
            }]),
        )],
    );
    let dna = DnaBundle::new(
        dna_manifest.try_into().unwrap(),
        vec![
            ("chat_integrity.wasm".into(), read("chat_integrity.wasm").into()),
            ("chat.wasm".into(), read("chat.wasm").into()),
        ],
    )
    .unwrap();

    // Les conversations sont des clones. La cellule de base reste vide : Holochain
    // 0.7.2 ne sait pas décrire une app sans elle (`CloneOnly` panique).
    let role = AppRoleManifest {
        name: "chat".into(),
        dna: AppRoleDnaManifest {
            path: Some("chat.dna".into()),
            modifiers: DnaModifiersOpt::none(),
            installed_hash: None,
            clone_limit: 100,
        },
        provisioning: Some(CellProvisioning::Create { deferred: false }),
    };
    let manifest = AppManifestCurrentBuilder::default()
        .name("holo-chat".into())
        .description(None)
        .roles(vec![role])
        .build()
        .unwrap()
        .into();
    let happ = AppBundle::new(manifest, [("chat.dna".to_string(), dna)])
        .unwrap()
        .pack()
        .unwrap();

    std::fs::write(root.join("app/holo-chat.happ"), &happ).unwrap();
    println!("app/holo-chat.happ : {} octets", happ.len());
}
