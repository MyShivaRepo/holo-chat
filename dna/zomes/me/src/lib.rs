//! Ce que mes appareils partagent : la liste des appareils, des contacts et ce
//! qui a été lu. L'espace est un clone de la DNA, isolé par un secret personnel.
use hdk::prelude::*;
use me_integrity::{
    Contact, Device, EntryTypes, Invite, LinkTypes, Profile, ReadMark, Removal, RemovalKind,
};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MyDevice {
    pub agent: AgentPubKey,
    pub name: String,
    /// Retiré de mes appareils, et pas réassocié depuis.
    pub removed: bool,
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

/// Les entrées rangées sous une ancre, avec leur auteur et leur date, de la plus ancienne
/// à la plus récente.
fn read_all<T>(
    anchor_name: &str,
    link_type: LinkTypes,
    network: bool,
) -> ExternResult<Vec<(AgentPubKey, Timestamp, T)>>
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
            all.push((record.action().author().clone(), record.action().timestamp(), entry));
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
    let removals = read_all::<Removal>("removals", LinkTypes::Removals, network)?;
    let mut devices: Vec<(MyDevice, Timestamp)> = Vec::new();
    for (agent, at, device) in read_all::<Device>("devices", LinkTypes::Devices, network)? {
        match devices.iter_mut().find(|(d, _)| d.agent == agent) {
            Some((known, last)) => (known.name, *last) = (device.name, at),
            None => devices.push((MyDevice { agent, name: device.name, removed: false }, at)),
        }
    }
    Ok(devices
        .into_iter()
        .map(|(mut device, last)| {
            let id = device.agent.to_string();
            // Une inscription postérieure au retrait vaut réassociation.
            device.removed = removals
                .iter()
                .any(|(_, at, r)| r.kind == RemovalKind::Device && r.id == id && *at > last);
            device
        })
        .collect())
}

/// Supprime un contact, une conversation, un message ou un appareil.
#[hdk_extern]
pub fn remove(removal: Removal) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::Removal(removal))?;
    create_link(anchor("removals")?, hash, LinkTypes::Removals, ())?;
    Ok(())
}

#[hdk_extern]
pub fn get_removals(network: bool) -> ExternResult<Vec<Removal>> {
    let removals = read_all::<Removal>("removals", LinkTypes::Removals, network)?;
    Ok(removals.into_iter().map(|(_, _, removal)| removal).collect())
}

/// Enregistre mon nom d'utilisateur : le dernier l'emporte.
#[hdk_extern]
pub fn set_profile(name: String) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::Profile(Profile { name }))?;
    create_link(anchor("profile")?, hash, LinkTypes::Profiles, ())?;
    Ok(())
}

#[hdk_extern]
pub fn get_profile(network: bool) -> ExternResult<Option<String>> {
    let names = read_all::<Profile>("profile", LinkTypes::Profiles, network)?;
    Ok(names.into_iter().last().map(|(_, _, profile)| profile.name))
}

/// Ajoute un contact ; sans effet s'il existe déjà (son label est conservé).
#[hdk_extern]
pub fn add_contact(contact: Contact) -> ExternResult<()> {
    if get_contacts(false)?.iter().any(|c| c.secret == contact.secret) {
        return Ok(());
    }
    rename_contact(contact)
}

/// Enregistre le label d'un contact : le dernier l'emporte.
#[hdk_extern]
pub fn rename_contact(contact: Contact) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::Contact(contact))?;
    create_link(anchor("contacts")?, hash, LinkTypes::Contacts, ())?;
    Ok(())
}

/// Mes contacts, dans l'ordre où ils ont été ajoutés.
#[hdk_extern]
pub fn get_contacts(network: bool) -> ExternResult<Vec<Contact>> {
    let removed: Vec<String> = get_removals(network)?
        .into_iter()
        .filter(|r| r.kind == RemovalKind::Contact)
        .map(|r| r.id)
        .collect();
    let mut contacts: Vec<Contact> = Vec::new();
    for (_, _, contact) in read_all::<Contact>("contacts", LinkTypes::Contacts, network)? {
        if removed.contains(&contact.secret) {
            continue;
        }
        match contacts.iter_mut().find(|c| c.secret == contact.secret) {
            Some(known) => known.label = contact.label,
            None => contacts.push(contact),
        }
    }
    Ok(contacts)
}

/// Dans l'espace provisoire d'un nouvel appareil : lui indiquer l'espace à rejoindre.
#[hdk_extern]
pub fn offer_space(space: String) -> ExternResult<()> {
    let hash = create_entry(EntryTypes::Invite(Invite { space }))?;
    create_link(anchor("invites")?, hash, LinkTypes::Invites, ())?;
    Ok(())
}

#[hdk_extern]
pub fn get_space_offer(network: bool) -> ExternResult<Option<String>> {
    let offers = read_all::<Invite>("invites", LinkTypes::Invites, network)?;
    Ok(offers.into_iter().next().map(|(_, _, invite)| invite.space))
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
    for (_, _, mark) in read_all::<ReadMark>("read", LinkTypes::ReadMarks, network)? {
        let up_to = marks.entry(mark.secret).or_insert(mark.up_to);
        *up_to = (*up_to).max(mark.up_to);
    }
    Ok(marks)
}
