//! Envoi et lecture des messages d'une conversation.
//! Une conversation = un clone de la DNA, isolé par son `network_seed`.
use chat_integrity::{EntryTypes, LinkTypes, Member, Message};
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

fn members_anchor() -> ExternResult<EntryHash> {
    Path::from("members").path_entry_hash()
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Participant {
    pub agent: AgentPubKey,
    pub name: String,
}

/// Signale ma présence à l'autre, sous mon nom (rien à faire s'il est déjà connu).
#[hdk_extern]
pub fn join(name: String) -> ExternResult<()> {
    let me = agent_info()?.agent_initial_pubkey;
    if get_members(false)?
        .iter()
        .any(|p| p.agent == me && p.name == name)
    {
        return Ok(());
    }
    let hash = create_entry(EntryTypes::Member(Member { name }))?;
    create_link(members_anchor()?, hash, LinkTypes::Members, ())?;
    Ok(())
}

/// Les appareils qui ont signalé leur présence, avec leur dernier nom.
#[hdk_extern]
pub fn get_members(network: bool) -> ExternResult<Vec<Participant>> {
    let (strategy, options) = sources(network);
    let mut links = get_links(
        LinkQuery::try_new(members_anchor()?, LinkTypes::Members)?,
        strategy,
    )?;
    links.sort_by_key(|link| link.timestamp);
    let mut members: Vec<Participant> = Vec::new();
    for link in links {
        let Some(hash) = link.target.into_action_hash() else {
            continue;
        };
        let Some(record) = get(hash, options.clone())? else {
            continue;
        };
        let Ok(Some(member)) = record.entry().to_app_option::<Member>() else {
            continue;
        };
        let agent = record.action().author().clone();
        match members.iter_mut().find(|p| p.agent == agent) {
            Some(known) => known.name = member.name,
            None => members.push(Participant {
                agent,
                name: member.name,
            }),
        }
    }
    Ok(members)
}
