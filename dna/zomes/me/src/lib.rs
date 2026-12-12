//! Ce que mes appareils partagent : la liste des appareils, des conversations et
//! ce qui a été lu. L'espace est un clone de la DNA, isolé par un secret personnel.
use hdk::prelude::*;
use me_integrity::{Conversation, Device, EntryTypes, LinkTypes, ReadMark};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MyDevice {
    pub agent: AgentPubKey,
    pub name: String,
}

fn anchor(name: &str) -> ExternResult<EntryHash> {
    Path::from(name).path_entry_hash()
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

/// Les entrées rangées sous une ancre, avec leur auteur, de la plus ancienne à la plus récente.
fn read_all<T>(
    anchor_name: &str,
    link_type: LinkTypes,
    network: bool,
) -> ExternResult<Vec<(AgentPubKey, T)>>
where
    T: TryFrom<SerializedBytes, Error = SerializedBytesError>,
{
    let (strategy, options) = sources(network);
    let mut links = get_links(
        LinkQuery::try_new(anchor(anchor_name)?, link_type)?,
        strategy,
    )?;
    links.sort_by_key(|link| link.timestamp);
    let mut all = Vec::new();
    for link in links {
        let Some(hash) = link.target.into_action_hash() else {
            continue;
        };
        let Some(record) = get(hash, options.clone())? else {
            continue;
        };
        if let Ok(Some(entry)) = record.entry().to_app_option::<T>() {
            all.push((record.action().author().clone(), entry));
        }
    }
    Ok(all)
}

/// Inscrit cet appareil (ou le renomme : le dernier nom l'emporte).
#[hdk_extern]
pub fn add_device(name: String) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::Device(Device { name }))?;
    create_link(anchor("devices")?, hash, LinkTypes::Devices, ())?;
    Ok(())
}

#[hdk_extern]
pub fn get_devices(network: bool) -> ExternResult<Vec<MyDevice>> {
    let mut devices: Vec<MyDevice> = Vec::new();
    for (agent, device) in read_all::<Device>("devices", LinkTypes::Devices, network)? {
        match devices.iter_mut().find(|d| d.agent == agent) {
            Some(known) => known.name = device.name,
            None => devices.push(MyDevice { agent, name: device.name }),
        }
    }
    Ok(devices)
}

#[hdk_extern]
pub fn add_conversation(secret: String) -> ExternResult<()> {
    if get_conversations(false)?.contains(&secret) {
        return Ok(());
    }
    let hash = create_entry(EntryTypes::Conversation(Conversation { secret }))?;
    create_link(anchor("conversations")?, hash, LinkTypes::Conversations, ())?;
    Ok(())
}

#[hdk_extern]
pub fn get_conversations(network: bool) -> ExternResult<Vec<String>> {
    let mut secrets: Vec<String> = Vec::new();
    for (_, conversation) in read_all::<Conversation>("conversations", LinkTypes::Conversations, network)? {
        if !secrets.contains(&conversation.secret) {
            secrets.push(conversation.secret);
        }
    }
    Ok(secrets)
}

#[hdk_extern]
pub fn mark_read(mark: ReadMark) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::ReadMark(mark))?;
    create_link(anchor("read")?, hash, LinkTypes::ReadMarks, ())?;
    Ok(())
}

/// Pour chaque conversation, la date la plus avancée lue sur l'un de mes appareils.
#[hdk_extern]
pub fn get_read_marks(network: bool) -> ExternResult<BTreeMap<String, Timestamp>> {
    let mut marks = BTreeMap::new();
    for (_, mark) in read_all::<ReadMark>("read", LinkTypes::ReadMarks, network)? {
        let up_to = marks.entry(mark.secret).or_insert(mark.up_to);
        *up_to = (*up_to).max(mark.up_to);
    }
    Ok(marks)
}
