use crate::db::crate_offline_uuid;
use crate::models::PlayerAccount;

pub fn create_offline_account(username: &str) -> anyhow::Result<PlayerAccount> {
    let clean = username.trim();
    if clean.len() < 3 || clean.len() > 16 {
        anyhow::bail!("Offline username must be between 3 and 16 characters");
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        anyhow::bail!("Offline username can only contain English letters, numbers, and underscores (_)");
    }

    let uuid = crate_offline_uuid(clean);
    Ok(PlayerAccount {
        id: uuid::Uuid::new_v4().to_string(),
        username: clean.to_string(),
        uuid,
        account_type: "offline".to_string(),
        access_token: Some("0".to_string()),
        refresh_token: None,
        expires_at: None,
        skin_url: None,
        is_active: true,
    })
}
