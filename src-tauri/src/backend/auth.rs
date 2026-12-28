use crate::backend::mojang::http_client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::time::Duration;

const MS_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MS_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MS_SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodePrompt {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthAccount {
    pub username: String,
    pub uuid: String,
    pub mc_access_token: String,
    pub ms_refresh_token: String,
    pub expires_at_unix: i64,
}

impl AuthAccount {
    pub fn is_expired(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        now + 60 >= self.expires_at_unix
    }
}

#[derive(Debug, Deserialize)]
struct MsTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MsTokenError {
    error: String,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XblResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XblClaims,
}

#[derive(Debug, Deserialize)]
struct XblClaims {
    xui: Vec<XblXui>,
}

#[derive(Debug, Deserialize)]
struct XblXui {
    uhs: String,
}

#[derive(Debug, Deserialize)]
struct XstsError {
    #[serde(rename = "XErr")]
    x_err: Option<u64>,
    #[serde(rename = "Message")]
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct McLoginResponse {
    access_token: String,
    expires_in: i64,
}

#[derive(Debug, Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
}

pub fn load_account(auth_file: &Path) -> Option<AuthAccount> {
    let raw = std::fs::read_to_string(auth_file).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_account(auth_file: &Path, account: &AuthAccount) -> Result<(), String> {
    if let Some(parent) = auth_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_string_pretty(account).map_err(|e| e.to_string())?;
    std::fs::write(auth_file, raw).map_err(|e| e.to_string())
}

pub fn delete_account(auth_file: &Path) {
    let _ = std::fs::remove_file(auth_file);
}

pub async fn start_device_code(client_id: &str) -> Result<DeviceCodePrompt, String> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err("Enter your Azure App Client ID first.".to_string());
    }

    let client = http_client()?;
    let resp = client
        .post(MS_DEVICE_CODE_URL)
        .form(&[("client_id", client_id), ("scope", MS_SCOPE)])
        .send()
        .await
        .map_err(|e| format!("Microsoft device code request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Microsoft rejected Client ID: {body}"));
    }

    resp.json::<DeviceCodePrompt>()
        .await
        .map_err(|e| format!("Invalid device code response: {e}"))
}

pub async fn complete_device_login(
    client_id: String,
    prompt: DeviceCodePrompt,
) -> Result<AuthAccount, String> {
    let ms_tokens = poll_device_code(&client_id, &prompt).await?;
    let refresh_token = ms_tokens
        .refresh_token
        .ok_or_else(|| "Microsoft did not return a refresh token".to_string())?;
    exchange_ms_token_for_minecraft(&ms_tokens.access_token, refresh_token).await
}

pub async fn refresh_account(
    client_id: String,
    old_refresh_token: String,
) -> Result<AuthAccount, String> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err("Missing Azure App Client ID for token refresh".to_string());
    }
    let client = http_client()?;
    let resp = client
        .post(MS_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", old_refresh_token.as_str()),
            ("scope", MS_SCOPE),
        ])
        .send()
        .await
        .map_err(|e| format!("Token refresh request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Session expired — please sign in again ({body})"));
    }

    let tokens: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid refresh response: {e}"))?;
    let new_refresh = tokens.refresh_token.unwrap_or(old_refresh_token);
    exchange_ms_token_for_minecraft(&tokens.access_token, new_refresh).await
}

async fn poll_device_code(
    client_id: &str,
    prompt: &DeviceCodePrompt,
) -> Result<MsTokenResponse, String> {
    let client = http_client()?;
    let mut interval = prompt.interval.max(3);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(prompt.expires_in.min(900));

    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err("Sign-in code expired. Please try again.".to_string());
        }

        tokio::time::sleep(Duration::from_secs(interval)).await;

        let resp = client
            .post(MS_TOKEN_URL)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", prompt.device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|e| format!("Polling failed: {e}"))?;

        if resp.status().is_success() {
            return resp
                .json::<MsTokenResponse>()
                .await
                .map_err(|e| format!("Invalid token JSON: {e}"));
        }

        let err: MsTokenError = resp
            .json()
            .await
            .map_err(|e| format!("Invalid error response: {e}"))?;

        match err.error.as_str() {
            "authorization_pending" => continue,
            "slow_down" => {
                interval += 3;
                continue;
            }
            "authorization_declined" => {
                return Err("Sign-in was declined in browser.".to_string());
            }
            "expired_token" => {
                return Err("Sign-in code expired. Please try again.".to_string());
            }
            other => {
                let desc = err.error_description.unwrap_or_default();
                return Err(format!("Microsoft sign-in failed ({other}): {desc}"));
            }
        }
    }
}

async fn exchange_ms_token_for_minecraft(
    ms_access_token: &str,
    ms_refresh_token: String,
) -> Result<AuthAccount, String> {
    let client = http_client()?;

    // 1. Xbox Live authentication
    let xbl_body = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });

    let xbl_resp = client
        .post(XBL_AUTH_URL)
        .json(&xbl_body)
        .send()
        .await
        .map_err(|e| format!("Xbox Live auth failed: {e}"))?;
    if !xbl_resp.status().is_success() {
        let txt = xbl_resp.text().await.unwrap_or_default();
        return Err(format!("Xbox Live rejected token: {txt}"));
    }
    let xbl: XblResponse = xbl_resp
        .json()
        .await
        .map_err(|e| format!("Invalid Xbox Live JSON: {e}"))?;
    let user_hash = xbl
        .display_claims
        .xui
        .first()
        .map(|u| u.uhs.clone())
        .ok_or_else(|| "Xbox Live response missing user hash (uhs)".to_string())?;

    // 2. XSTS token for Minecraft Services
    let xsts_body = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl.token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });

    let xsts_resp = client
        .post(XSTS_AUTH_URL)
        .json(&xsts_body)
        .send()
        .await
        .map_err(|e| format!("XSTS auth failed: {e}"))?;
    if !xsts_resp.status().is_success() {
        let err_text = xsts_resp.text().await.unwrap_or_default();
        if let Ok(xerr) = serde_json::from_str::<XstsError>(&err_text) {
            return Err(format_xsts_error(xerr.x_err, xerr.message));
        }
        return Err(format!("XSTS rejected request: {err_text}"));
    }
    let xsts: XblResponse = xsts_resp
        .json()
        .await
        .map_err(|e| format!("Invalid XSTS JSON: {e}"))?;

    // 3. Minecraft Services login
    let mc_body = json!({
        "identityToken": format!("XBL3.0 x={user_hash};{}", xsts.token)
    });
    let mc_resp = client
        .post(MC_LOGIN_URL)
        .json(&mc_body)
        .send()
        .await
        .map_err(|e| format!("Minecraft login failed: {e}"))?;
    if !mc_resp.status().is_success() {
        let txt = mc_resp.text().await.unwrap_or_default();
        return Err(format!("Minecraft Services rejected login: {txt}"));
    }
    let mc: McLoginResponse = mc_resp
        .json()
        .await
        .map_err(|e| format!("Invalid Minecraft login JSON: {e}"))?;

    // 4. Fetch Minecraft profile (verifies game ownership)
    let profile_resp = client
        .get(MC_PROFILE_URL)
        .bearer_auth(&mc.access_token)
        .send()
        .await
        .map_err(|e| format!("Profile request failed: {e}"))?;
    if !profile_resp.status().is_success() {
        return Err(
            "This Microsoft account does not own Minecraft: Java Edition (or has no profile yet)."
                .to_string(),
        );
    }
    let profile: McProfileResponse = profile_resp
        .json()
        .await
        .map_err(|e| format!("Invalid Minecraft profile JSON: {e}"))?;

    let expires_at_unix = chrono::Utc::now().timestamp() + mc.expires_in;

    Ok(AuthAccount {
        username: profile.name,
        uuid: format_uuid(&profile.id),
        mc_access_token: mc.access_token,
        ms_refresh_token,
        expires_at_unix,
    })
}

fn format_uuid(raw: &str) -> String {
    let clean = raw.replace('-', "");
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        raw.to_string()
    }
}

fn format_xsts_error(code: Option<u64>, message: Option<String>) -> String {
    match code {
        Some(2148916233) => {
            "This Microsoft account has no Xbox profile yet. Sign in at xbox.com once to create it."
                .to_string()
        }
        Some(2148916235) => "Xbox Live is not available in this account's country/region.".to_string(),
        Some(2148916236) | Some(2148916237) => {
            "This account requires adult verification on Xbox Live.".to_string()
        }
        Some(2148916238) => {
            "Child account must be added to a Microsoft Family before signing in.".to_string()
        }
        _ => format!(
            "Xbox XSTS error {:?}: {}",
            code,
            message.unwrap_or_else(|| "Unknown error".to_string())
        ),
    }
}
