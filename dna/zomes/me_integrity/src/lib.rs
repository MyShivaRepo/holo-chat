//! Espace privé entre les appareils d'un même utilisateur.
//! Tout y est ajouté, rien n'est modifié ni effacé : la dernière valeur l'emporte.
use hdi::prelude::*;

pub const MAX_NAME_CHARS: usize = 60;
pub const MAX_SECRET_CHARS: usize = 200;

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Device {
    pub name: String,
}

/// Le nom sous lequel je souhaite être vu par les autres.
#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Profile {
    pub name: String,
}

/// Un contact : la conversation partagée avec lui et le nom que je lui donne.
#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Contact {
    pub secret: String,
    pub label: String,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct ReadMark {
    pub secret: String,
    /// Date du dernier message lu.
    pub up_to: Timestamp,
}

/// Déposé dans l'espace provisoire d'un appareil à associer : l'espace à rejoindre.
#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Invite {
    pub space: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub enum RemovalKind {
    Contact,
    Conversation,
    Message,
    Device,
}

/// Une suppression, valable pour tous mes appareils. Elle masque, sans détruire.
#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Removal {
    pub kind: RemovalKind,
    /// Secret du contact ou de la conversation, empreinte du message ou clé de l'appareil.
    pub id: String,
    /// Conversation : les messages envoyés jusqu'à cette date sont masqués.
    pub up_to: Timestamp,
}

#[derive(Serialize, Deserialize)]
#[hdk_entry_types]
#[unit_enum(UnitEntryTypes)]
pub enum EntryTypes {
    Device(Device),
    Contact(Contact),
    ReadMark(ReadMark),
    Invite(Invite),
    Profile(Profile),
    Removal(Removal),
}

#[hdk_link_types]
pub enum LinkTypes {
    Devices,
    Contacts,
    ReadMarks,
    Invites,
    Profiles,
    Removals,
}

#[hdk_extern]
pub fn validate(op: Op) -> ExternResult<ValidateCallbackResult> {
    let invalid = |why: &str| Ok(ValidateCallbackResult::Invalid(why.into()));
    let fits = |text: &str, max: usize| !text.trim().is_empty() && text.chars().count() <= max;
    match op.flattened::<EntryTypes, LinkTypes>()? {
        FlatOp::CreateEntry(OpEntry::CreateEntry { app_entry, .. }) => match app_entry {
            EntryTypes::Device(d) if !fits(&d.name, MAX_NAME_CHARS) => invalid("nom d'appareil invalide"),
            EntryTypes::Contact(c) if !fits(&c.secret, MAX_SECRET_CHARS) => invalid("contact invalide"),
            EntryTypes::Contact(c) if !fits(&c.label, MAX_NAME_CHARS) => invalid("label invalide"),
            EntryTypes::Invite(i) if !fits(&i.space, MAX_SECRET_CHARS) => invalid("invitation invalide"),
            EntryTypes::Profile(p) if !fits(&p.name, MAX_NAME_CHARS) => invalid("nom d'utilisateur invalide"),
            EntryTypes::Removal(r) if !fits(&r.id, MAX_SECRET_CHARS) => invalid("suppression invalide"),
            _ => Ok(ValidateCallbackResult::Valid),
        },
        FlatOp::Update(_) | FlatOp::Delete(_) => invalid("rien ne se modifie dans cet espace"),
        FlatOp::Link(OpLink::DeleteLink { .. }) => invalid("rien ne s'efface dans cet espace"),
        _ => Ok(ValidateCallbackResult::Valid),
    }
}
