use super::*;
use presage::libsignal_service::{
    configuration::ServiceConfiguration,
    groups_v2::{
        GroupInviteLink, GroupMemberCandidate, GroupOperations, GroupsManager,
        InMemoryCredentialsCache, Role, decrypt_group,
    },
    messagepipe::ServiceCredentials,
    protocol::Aci,
    push_service::PushService,
    zkgroup::{
        groups::{GroupMasterKey, GroupSecretParams},
        profiles::{ExpiringProfileKeyCredential, ProfileKey},
    },
};
use presage::proto::{GroupChange, group_change::Actions};
use prost::Message;
use rand::RngCore;

fn credentials(client: &Client) -> Result<ServiceCredentials> {
    let reg = client.registration_data();
    let v = serde_json::to_value(reg)?;
    let password = v["password"]
        .as_str()
        .context("Thiếu thông tin xác thực Signal")?
        .to_owned();
    Ok(ServiceCredentials {
        aci: Some(reg.service_ids.aci),
        pni: Some(reg.service_ids.pni),
        phonenumber: reg
            .phone_number
            .to_string()
            .parse()
            .map_err(|e| anyhow::anyhow!("{e:?}"))?,
        password: Some(password),
        device_id: reg.device_id.and_then(|d| d.try_into().ok()),
    })
}

async fn manager(
    client: &Client,
) -> Result<(
    GroupsManager<InMemoryCredentialsCache>,
    presage::libsignal_service::websocket::SignalWebSocket<
        presage::libsignal_service::websocket::Identified,
    >,
)> {
    let reg = client.registration_data();
    let cfg: ServiceConfiguration = reg.signal_servers.into();
    let creds = credentials(client)?;
    let mut identified = PushService::new(reg.signal_servers, Some(creds.clone()), "Sam-AIO");
    let mut unidentified = PushService::new(reg.signal_servers, None, "Sam-AIO");
    let unid_ws = unidentified
        .ws("/v1/websocket/", "/v1/keepalive", &[], None)
        .await?;
    let id_ws = identified
        .ws("/v1/websocket/", "/v1/keepalive", &[], Some(creds))
        .await?;
    let gm = GroupsManager::new(
        reg.service_ids.clone(),
        identified,
        unid_ws,
        InMemoryCredentialsCache::default(),
        cfg.zkgroup_server_public_params,
    );
    Ok((gm, id_ws))
}

async fn profile_credential(
    ws: &mut presage::libsignal_service::websocket::SignalWebSocket<
        presage::libsignal_service::websocket::Identified,
    >,
    aci: Aci,
    key: ProfileKey,
    params: &presage::libsignal_service::zkgroup::ServerPublicParams,
) -> Result<ExpiringProfileKeyCredential> {
    let mut rng = rand::rng();
    Ok(ws
        .retrieve_expiring_profile_key_credential(&mut rng, aci, key, params)
        .await?)
}

fn ops(master_key: &[u8; 32]) -> GroupOperations {
    let params = GroupSecretParams::derive_from_master_key(GroupMasterKey::new(*master_key));
    GroupOperations::new(params)
}

async fn save_and_notify(
    client: &mut Client,
    gm: &mut GroupsManager<InMemoryCredentialsCache>,
    master_key: [u8; 32],
    change: Option<GroupChange>,
) -> Result<String> {
    let mut rng = rand::rng();
    let enc = gm.fetch_encrypted_group(&mut rng, &master_key).await?;
    let dec = decrypt_group(&master_key, enc).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let rev = dec.version;
    let title = dec.title.clone();
    let model: presage::model::groups::Group = dec.into();
    client.store().save_group(master_key, model).await?;
    let ts = now();
    let d = DataMessage {
        timestamp: Some(ts),
        group_v2: Some(GroupContextV2 {
            master_key: Some(master_key.to_vec()),
            revision: Some(rev),
            group_change: change.map(|c| c.encode_to_vec()),
        }),
        ..Default::default()
    };
    let _ = client.send_message_to_group(&master_key, d, ts).await;
    Ok(title)
}

pub async fn members(
    client: &Client,
    names: &HashMap<String, String>,
    me: ServiceId,
    master_key: [u8; 32],
) -> Result<Value> {
    let group = client
        .store()
        .group(master_key)
        .await?
        .context("Không tìm thấy nhóm Signal")?;
    let my_id = me.service_id_string();
    let mut list = Vec::with_capacity(group.members.len());
    for m in &group.members {
        let service = ServiceId::Aci(m.aci);
        let id = service.service_id_string();
        let name = match names.get(&id).filter(|n| !n.trim().is_empty() && *n != &id) {
            Some(name) => name.clone(),
            None => client.store().profile(service.raw_uuid(), m.profile_key).await
                .ok().flatten().and_then(|p| p.name).map(|n| n.to_string())
                .filter(|n| !n.trim().is_empty()).unwrap_or_else(|| id[..8].to_owned()),
        };
        list.push(json!({
            "id": id,
            "name": name,
            "admin": matches!(m.role, Role::Administrator),
            "isMe": id == my_id,
        }));
    }
    Ok(json!({
        "title": group.title,
        "description": group.description,
        "revision": group.revision,
        "members": list,
    }))
}

pub async fn create(
    client: &mut Client,
    title: &str,
    member_ids: &[String],
) -> Result<([u8; 32], String)> {
    let title = title.trim();
    ensure!(!title.is_empty(), "Nhập tên nhóm");
    let (mut gm, mut ws) = manager(client).await?;
    let params = gm.server_public_params().clone();
    let reg = client.registration_data().clone();
    let self_cred = profile_credential(&mut ws, reg.service_ids.aci(), reg.profile_key(), &params)
        .await
        .context("Không lấy được chứng chỉ hồ sơ Signal của bạn")?;

    let mut candidates = Vec::new();
    for raw in member_ids {
        let Some(sid) = ServiceId::parse_from_service_id_string(raw) else {
            continue;
        };
        if sid == ServiceId::Aci(reg.service_ids.aci()) {
            continue;
        }
        let cred = match sid {
            ServiceId::Aci(aci) => {
                if let Ok(Some(pk)) = client.store().profile_key(&sid).await {
                    profile_credential(&mut ws, aci, pk, &params).await.ok()
                } else {
                    None
                }
            }
            _ => None,
        };
        candidates.push(GroupMemberCandidate {
            service_id: sid,
            credential: cred,
        });
    }

    let mut master_key = [0u8; 32];
    rand::rng().fill_bytes(&mut master_key);
    let mut rng = rand::rng();
    let group_proto = ops(&master_key)
        .encrypt_group_with_credentials(
            title,
            None,
            None,
            None,
            &self_cred,
            &candidates,
            &params,
            String::new(),
            &mut rng,
        )
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    gm.create_group(&mut rng, &master_key, group_proto).await?;
    let title = save_and_notify(client, &mut gm, master_key, None).await?;
    Ok((master_key, title))
}

pub async fn rename(client: &mut Client, master_key: [u8; 32], title: &str) -> Result<String> {
    let title = title.trim();
    ensure!(!title.is_empty(), "Tên nhóm không được trống");
    let current = client
        .store()
        .group(master_key)
        .await?
        .context("Không tìm thấy nhóm")?;
    let (mut gm, _) = manager(client).await?;
    let mut rng = rand::rng();
    let actions = Actions {
        version: current.revision + 1,
        modify_title: Some(ops(&master_key).build_modify_title_action(title, &mut rng)),
        ..Default::default()
    };
    let change = gm.modify_group(&mut rng, &master_key, actions).await?;
    let new_title = save_and_notify(client, &mut gm, master_key, Some(change)).await?;
    Ok(new_title)
}

pub async fn add_members(
    client: &mut Client,
    master_key: [u8; 32],
    member_ids: &[String],
) -> Result<usize> {
    let current = client
        .store()
        .group(master_key)
        .await?
        .context("Không tìm thấy nhóm")?;
    let (mut gm, mut ws) = manager(client).await?;
    let params = gm.server_public_params().clone();
    let gops = ops(&master_key);
    let mut actions = Actions {
        version: current.revision + 1,
        ..Default::default()
    };
    let mut added = 0usize;
    for raw in member_ids {
        let Some(sid) = ServiceId::parse_from_service_id_string(raw) else {
            continue;
        };
        if let ServiceId::Aci(aci) = sid {
            if let Ok(Some(pk)) = client.store().profile_key(&sid).await
                && let Ok(cred) = profile_credential(&mut ws, aci, pk, &params).await
            {
                actions
                    .add_members
                    .push(gops.build_add_member_action_with_credential(
                        &cred,
                        Role::Default,
                        &params,
                    ));
                added += 1;
                continue;
            }
        }
        if let Ok(pending) = gops.build_add_pending_member_action(
            sid,
            client.registration_data().service_ids.aci(),
            Role::Default,
        ) {
            actions.add_members_pending_profile_key.push(pending);
            added += 1;
        }
    }
    ensure!(added > 0, "Chọn ít nhất 1 thành viên hợp lệ");
    let mut rng = rand::rng();
    let change = gm.modify_group(&mut rng, &master_key, actions).await?;
    save_and_notify(client, &mut gm, master_key, Some(change)).await?;
    Ok(added)
}

pub async fn remove_member(client: &mut Client, master_key: [u8; 32], target: &str) -> Result<()> {
    let Some(ServiceId::Aci(aci)) = ServiceId::parse_from_service_id_string(target) else {
        bail!("Thành viên không hợp lệ");
    };
    let current = client
        .store()
        .group(master_key)
        .await?
        .context("Không tìm thấy nhóm")?;
    let (mut gm, _) = manager(client).await?;
    let actions = Actions {
        version: current.revision + 1,
        delete_members: vec![
            ops(&master_key)
                .build_remove_member_action(aci)
                .map_err(|e| anyhow::anyhow!("{e:?}"))?,
        ],
        ..Default::default()
    };
    let mut rng = rand::rng();
    let change = gm.modify_group(&mut rng, &master_key, actions).await?;
    save_and_notify(client, &mut gm, master_key, Some(change)).await?;
    Ok(())
}

pub async fn leave(client: &mut Client, master_key: [u8; 32]) -> Result<()> {
    let my_aci = client.registration_data().service_ids.aci();
    let target = ServiceId::Aci(my_aci).service_id_string();
    remove_member(client, master_key, &target).await
}

pub async fn join_link(client: &mut Client, url: &str) -> Result<([u8; 32], String)> {
    let link = GroupInviteLink::parse(url.trim())
        .context("Liên kết nhóm Signal không hợp lệ (cần dạng https://signal.group/#...)")?;
    let (mut gm, mut ws) = manager(client).await?;
    let params = gm.server_public_params().clone();
    let reg = client.registration_data().clone();
    let self_cred = profile_credential(&mut ws, reg.service_ids.aci(), reg.profile_key(), &params)
        .await
        .context("Không lấy được chứng chỉ hồ sơ Signal của bạn")?;
    let mut rng = rand::rng();
    let info = gm.group_join_info(&mut rng, &link).await?;
    let gops = ops(&link.master_key);
    let actions = Actions {
        version: info.version + 1,
        add_members: vec![gops.build_join_from_invite_link_action(&self_cred, &params)],
        ..Default::default()
    };
    let change = gm
        .modify_group_from_invite_link(&mut rng, &link, actions)
        .await?;
    let title = save_and_notify(client, &mut gm, link.master_key, Some(change)).await?;
    Ok((link.master_key, title))
}
