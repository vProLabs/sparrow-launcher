use super::errors::{minecraft_login_error, xbox_error};
use super::http::http_agent;
use super::{MC_ENTITLEMENTS_URL, MC_LOGIN_URL, MC_PROFILE_URL, XBL_AUTH_URL, XSTS_AUTH_URL};
use crate::domain::errors::{AppError, AppResult};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
struct XblResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: DisplayClaims,
}

#[derive(Debug, Clone, Deserialize)]
struct DisplayClaims {
    xui: Vec<XuiClaim>,
}

#[derive(Debug, Clone, Deserialize)]
struct XuiClaim {
    uhs: String,
    #[serde(default)]
    xid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct McLoginResponse {
    access_token: String,
}

#[derive(Debug, Clone, Deserialize)]
struct McEntitlementsResponse {
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McSkin>,
}

#[derive(Debug, Clone, Deserialize)]
struct McSkin {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    variant: String,
}

pub struct McAuthResult {
    pub username: String,
    pub uuid: String,
    pub xuid: Option<String>,
    pub entitled: bool,
    pub mc_access_token: String,
    pub skin_url: Option<String>,
    pub skin_variant: Option<String>,
}

pub fn complete_microsoft_auth(ms_access_token: &str) -> AppResult<McAuthResult> {
    // 1) XBL
    let xbl_body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("t={}", ms_access_token)
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let mut xbl_resp = http_agent()
        .post(XBL_AUTH_URL)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(xbl_body.to_string().as_str())
        .map_err(|e| AppError::Auth(format!("XBL auth failed: {e}")))?;
    let xbl_status = xbl_resp.status().as_u16();
    let xbl_text = xbl_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("XBL read failed: {e}")))?;
    if !(200..300).contains(&xbl_status) {
        return Err(xbox_error(xbl_status, &xbl_text));
    }
    let xbl: XblResponse = serde_json::from_str(&xbl_text)
        .map_err(|e| AppError::Auth(format!("XBL parse failed: {e}")))?;
    let claim = xbl
        .display_claims
        .xui
        .first()
        .ok_or_else(|| AppError::Auth("XBL response missing uhs".into()))?;
    let uhs = claim.uhs.clone();
    let xuid = claim.xid.clone();

    // 2) XSTS
    let xsts_body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl.token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let mut xsts_resp = http_agent()
        .post(XSTS_AUTH_URL)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(xsts_body.to_string().as_str())
        .map_err(|e| AppError::Auth(format!("XSTS failed: {e}")))?;
    let xsts_status = xsts_resp.status().as_u16();
    let xsts_text = xsts_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("XSTS read failed: {e}")))?;
    if !(200..300).contains(&xsts_status) {
        return Err(xbox_error(xsts_status, &xsts_text));
    }
    let xsts: XblResponse = serde_json::from_str(&xsts_text)
        .map_err(|e| AppError::Auth(format!("XSTS parse failed: {e}")))?;

    // 3) MC login
    let mc_body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={};{}", uhs, xsts.token)
    });
    let mut mc_resp = http_agent()
        .post(MC_LOGIN_URL)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(mc_body.to_string().as_str())
        .map_err(|e| AppError::Auth(format!("MC login failed: {e}")))?;
    let mc_status = mc_resp.status().as_u16();
    let mc_text = mc_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("MC login read failed: {e}")))?;
    if !(200..300).contains(&mc_status) {
        return Err(minecraft_login_error(mc_status, &mc_text));
    }
    let mc: McLoginResponse = serde_json::from_str(&mc_text)
        .map_err(|e| AppError::Auth(format!("MC login parse failed: {e}")))?;

    // 4) Entitlements
    let mut ent_resp = http_agent()
        .get(MC_ENTITLEMENTS_URL)
        .header("Authorization", &format!("Bearer {}", mc.access_token))
        .call()
        .map_err(|e| AppError::Auth(format!("Entitlements failed: {e}")))?;
    let ent_status = ent_resp.status().as_u16();
    let ent_text = ent_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("Entitlements read failed: {e}")))?;
    if !(200..300).contains(&ent_status) {
        return Err(AppError::Auth(format!(
            "Minecraft entitlements check failed (HTTP {ent_status})."
        )));
    }
    let ent: McEntitlementsResponse = serde_json::from_str(&ent_text)
        .map_err(|e| AppError::Auth(format!("Entitlements parse failed: {e}")))?;

    // 5) Profile. A 200 profile is authoritative proof of Java Edition ownership;
    // mcstore can be empty for some Game Pass accounts.
    let mut prof_resp = http_agent()
        .get(MC_PROFILE_URL)
        .header("Authorization", &format!("Bearer {}", mc.access_token))
        .call()
        .map_err(|e| AppError::Auth(format!("Profile failed: {e}")))?;
    let prof_status = prof_resp.status().as_u16();
    let prof_text = prof_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::Auth(format!("Profile read failed: {e}")))?;
    if prof_status == 404 {
        return Err(AppError::Auth(
            "This Microsoft account does not own Minecraft: Java Edition (no profile found)."
                .into(),
        ));
    }
    if !(200..300).contains(&prof_status) {
        return Err(AppError::Auth(format!(
            "Minecraft profile check failed (HTTP {prof_status})."
        )));
    }
    let prof: McProfileResponse = serde_json::from_str(&prof_text)
        .map_err(|e| AppError::Auth(format!("Profile parse failed: {e}")))?;
    let entitled = !ent.items.is_empty() || prof_status == 200;
    let active_skin = prof
        .skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE"))
        .or_else(|| prof.skins.first());
    let skin_url = active_skin.map(|s| {
        if s.url.starts_with("http://") {
            format!("https://{}", &s.url["http://".len()..])
        } else {
            s.url.clone()
        }
    });
    let skin_variant = active_skin
        .map(|s| s.variant.clone())
        .filter(|v| !v.is_empty());
    let _ = active_skin.map(|s| s.id.len());

    Ok(McAuthResult {
        username: prof.name,
        uuid: prof.id,
        xuid,
        entitled,
        mc_access_token: mc.access_token,
        skin_url,
        skin_variant,
    })
}
