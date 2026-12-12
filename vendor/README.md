# Code tiers vendorisé

| Dossier | Origine | Modification |
|---|---|---|
| `runtime`, `tauri-plugin-holochain` | [holochain/runtime-tauri](https://github.com/holochain/runtime-tauri) @ `aa3964a` (MIT OR Apache-2.0) | contrôle de longueur du chemin de socket désactivé sur iOS/macOS ; dev-dependencies et tests retirés |
| `sysinfo` | [sysinfo 0.38.4](https://crates.io/crates/sysinfo) (MIT) | `open_files()` renvoie `None` sur iOS |
