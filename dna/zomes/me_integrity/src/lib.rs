//! Espace privé entre les appareils d'un même utilisateur.
//! Tout y est ajouté, rien n'est modifié ni effacé.
use hdi::prelude::*;

pub const MAX_NAME_CHARS: usize = 60;
pub const MAX_SECRET_CHARS: usize = 200;

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Device {
    pub name: String,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Conversation {
    pub secret: String,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct ReadMark {
    pub secret: String,
    /// Date du dernier message lu.
    pub up_to: Timestamp,
}

#[derive(Serialize, Deserialize)]
#[hdk_entry_types]
#[unit_enum(UnitEntryTypes)]
pub enum EntryTypes {
    Device(Device),
    Conversation(Conversation),
    ReadMark(ReadMark),
}

#[hdk_link_types]
pub enum LinkTypes {
    Devices,
    Conversations,
    ReadMarks,
}

#[hdk_extern]
pub fn validate(op: Op) -> ExternResult<ValidateCallbackResult> {
    let invalid = |why: &str| Ok(ValidateCallbackResult::Invalid(why.into()));
    let fits = |text: &str, max: usize| !text.trim().is_empty() && text.chars().count() <= max;
    match op.flattened::<EntryTypes, LinkTypes>()? {
        FlatOp::CreateEntry(OpEntry::CreateEntry { app_entry, .. }) => match app_entry {
            EntryTypes::Device(d) if !fits(&d.name, MAX_NAME_CHARS) => invalid("nom d'appareil invalide"),
            EntryTypes::Conversation(c) if !fits(&c.secret, MAX_SECRET_CHARS) => invalid("conversation invalide"),
            _ => Ok(ValidateCallbackResult::Valid),
        },
        FlatOp::Update(_) | FlatOp::Delete(_) => invalid("rien ne se modifie dans cet espace"),
        FlatOp::Link(OpLink::DeleteLink { .. }) => invalid("rien ne s'efface dans cet espace"),
        _ => Ok(ValidateCallbackResult::Valid),
    }
}
