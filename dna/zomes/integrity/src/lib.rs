//! Règles de la conversation : des messages que personne ne modifie ni n'efface.
use hdi::prelude::*;

/// Longueur maximale d'un message, en caractères.
pub const MAX_TEXT_CHARS: usize = 4000;

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Message {
    pub text: String,
}

/// Longueur maximale d'un nom d'utilisateur, en caractères.
pub const MAX_NAME_CHARS: usize = 60;

/// Signale qu'un appareil a rejoint la conversation, sous le nom de son utilisateur.
#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Member {
    pub name: String,
}

#[derive(Serialize, Deserialize)]
#[hdk_entry_types]
#[unit_enum(UnitEntryTypes)]
pub enum EntryTypes {
    Message(Message),
    Member(Member),
}

#[hdk_link_types]
pub enum LinkTypes {
    Messages,
    Members,
}

#[hdk_extern]
pub fn validate(op: Op) -> ExternResult<ValidateCallbackResult> {
    let invalid = |why: &str| Ok(ValidateCallbackResult::Invalid(why.into()));
    match op.flattened::<EntryTypes, LinkTypes>()? {
        FlatOp::CreateEntry(OpEntry::CreateEntry {
            app_entry: EntryTypes::Message(message),
            ..
        }) => {
            if message.text.trim().is_empty() {
                invalid("message vide")
            } else if message.text.chars().count() > MAX_TEXT_CHARS {
                invalid("message trop long")
            } else {
                Ok(ValidateCallbackResult::Valid)
            }
        }
        FlatOp::CreateEntry(OpEntry::CreateEntry {
            app_entry: EntryTypes::Member(member),
            ..
        }) if member.name.trim().is_empty() || member.name.chars().count() > MAX_NAME_CHARS => {
            invalid("nom invalide")
        }
        FlatOp::Update(_) | FlatOp::Delete(_) => invalid("un message ne se modifie pas"),
        FlatOp::Link(OpLink::DeleteLink { .. }) => invalid("un message ne s'efface pas"),
        _ => Ok(ValidateCallbackResult::Valid),
    }
}
