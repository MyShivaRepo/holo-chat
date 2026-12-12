//! Envoi et lecture des messages d'une conversation.
//! Une conversation = un clone de la DNA, isolé par son `network_seed`.
use chat_integrity::{EntryTypes, LinkTypes, Message};
use hdk::prelude::*;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ChatMessage {
    pub hash: ActionHash,
    pub author: AgentPubKey,
    pub sent_at: Timestamp,
    pub text: String,
}

fn anchor() -> ExternResult<EntryHash> {
    Path::from("messages").path_entry_hash()
}

#[hdk_extern]
pub fn send_message(text: String) -> ExternResult<ActionHash> {
    let hash = create_entry(EntryTypes::Message(Message { text }))?;
    create_link(anchor()?, hash.clone(), LinkTypes::Messages, ())?;
    Ok(hash)
}

/// Tous les messages connus de la conversation, du plus ancien au plus récent.
#[hdk_extern]
pub fn get_messages(_: ()) -> ExternResult<Vec<ChatMessage>> {
    let links = get_links(
        LinkQuery::try_new(anchor()?, LinkTypes::Messages)?,
        GetStrategy::default(),
    )?;
    let mut messages = Vec::new();
    for link in links {
        let Some(hash) = link.target.into_action_hash() else {
            continue;
        };
        // Un message pas encore arrivé sera lu à la prochaine interrogation.
        let Some(record) = get(hash.clone(), GetOptions::default())? else {
            continue;
        };
        let Ok(Some(message)) = record.entry().to_app_option::<Message>() else {
            continue;
        };
        messages.push(ChatMessage {
            hash,
            author: record.action().author().clone(),
            sent_at: record.action().timestamp(),
            text: message.text,
        });
    }
    messages.sort_by_key(|m| m.sent_at);
    Ok(messages)
}
