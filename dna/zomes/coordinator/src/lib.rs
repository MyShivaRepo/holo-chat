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

/// `network` : interroger aussi les autres appareils. Sinon on lit ce qui est déjà
/// arrivé ici (par publication et « gossip »), sans charger le relais.
fn sources(network: bool) -> (GetStrategy, GetOptions) {
    if network {
        (GetStrategy::Network, GetOptions::network())
    } else {
        (GetStrategy::Local, GetOptions::local())
    }
}

#[hdk_extern]
pub fn send_message(text: String) -> ExternResult<ActionHash> {
    let hash = create_entry(EntryTypes::Message(Message { text }))?;
    create_link(anchor()?, hash.clone(), LinkTypes::Messages, ())?;
    Ok(hash)
}

/// Tous les messages connus de la conversation, du plus ancien au plus récent.
#[hdk_extern]
pub fn get_messages(network: bool) -> ExternResult<Vec<ChatMessage>> {
    let (strategy, options) = sources(network);
    let links = get_links(
        LinkQuery::try_new(anchor()?, LinkTypes::Messages)?,
        strategy,
    )?;
    let mut messages = Vec::new();
    for link in links {
        let Some(hash) = link.target.into_action_hash() else {
            continue;
        };
        // Un message pas encore arrivé sera lu à la prochaine interrogation.
        let Some(record) = get(hash.clone(), options.clone())? else {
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
