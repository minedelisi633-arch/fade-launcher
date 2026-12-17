use tauri::{AppHandle, Emitter, Manager};

use crust_core::authenticator::Account;

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::state::AppState;

/// Microsoft giris sonucunun yayinlandigi olay adi.
pub const MICROSOFT_EVENT: &str = "auth://microsoft";
/// Uygulama ici giris penceresinin etiketi.
const AUTH_WINDOW: &str = "auth";

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftCode {
    pub flow_id: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub message: String,
    pub expires_in: u64,
    pub client_id: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftResult {
    pub flow_id: String,
    /// done | error | cancelled
    pub status: String,
    pub account: Option<db::accounts::AccountSummary>,
    pub message: String,
}

/// Cihaz kodu akisini baslatir. Kullanici kodu arayuzde gosterilir,
/// sonuc `auth://microsoft` olayi ile gelir.
#[tauri::command]
pub async fn accounts_microsoft_begin(
    app: AppHandle,
    client_id: Option<String>,
) -> Result<MicrosoftCode, AppError> {
    let auth_impl = {
        let state = app.state::<AppState>();
        match client_id.as_deref().map(str::trim) {
            Some(value) if !value.is_empty() => auth::AuthenticatorWithId::custom(&state, value),
            _ => auth::AuthenticatorWithId::official(&state),
        }
    };

    let selected_client_id = auth_impl.0.microsoft().oauth().client_id().to_string();

    let code = auth_impl
        .0
        .microsoft()
        .request_device_code()
        .await
        .map_err(|error| AppError::Minecraft(format!("Microsoft kodu alinamadi: {error}")))?;

    let flow_id = auth::new_id();
    let info = MicrosoftCode {
        flow_id: flow_id.clone(),
        user_code: code.user_code.clone(),
        verification_uri: code.verification_uri.clone(),
        verification_uri_complete: code.verification_uri_complete(),
        message: code.message.clone(),
        expires_in: code.expires_in,
        client_id: selected_client_id.clone(),
    };

    let task_app = app.clone();
    let task_flow = flow_id.clone();
    let task_client = selected_client_id.clone();

    let handle = tauri::async_runtime::spawn(async move {
        let result = wait_for_account(auth_impl, &code).await;

        let state = task_app.state::<AppState>();
        let payload = match result {
            Ok(account) => {
                let stored = auth::store(
                    &state,
                    &auth::new_id(),
                    auth::KIND_MICROSOFT,
                    &account,
                    Some(&task_client),
                    account
                        .profile
                        .skins
                        .first()
                        .map(|skin| skin.url.clone())
                        .as_deref(),
                );

                match stored {
                    Ok(summary) => MicrosoftResult {
                        flow_id: task_flow.clone(),
                        status: "done".to_string(),
                        account: Some(summary),
                        message: "Microsoft hesabi eklendi".to_string(),
                    },
                    Err(error) => MicrosoftResult {
                        flow_id: task_flow.clone(),
                        status: "error".to_string(),
                        account: None,
                        message: error.to_string(),
                    },
                }
            }
            Err(error) => MicrosoftResult {
                flow_id: task_flow.clone(),
                status: "error".to_string(),
                account: None,
                message: error.to_string(),
            },
        };

        if payload.status != "done" {
            tracing::warn!(flow = %task_flow, "Microsoft girisi tamamlanamadi");
        } else {
            tracing::info!(flow = %task_flow, "Microsoft hesabi eklendi");
        }

        let _ = task_app.emit(MICROSOFT_EVENT, payload);
        state.auth.remove(&task_flow);
    });

    app.state::<AppState>().auth.insert(flow_id.clone(), handle);
    Ok(info)
}

async fn wait_for_account(
    auth_impl: auth::AuthenticatorWithId,
    code: &crust_core::providers::microsoft::DeviceCode,
) -> Result<Account, AppError> {
    let session = auth_impl
        .0
        .microsoft()
        .wait_device_code(code)
        .await
        .map_err(|error| AppError::Minecraft(format!("Microsoft girisi basarisiz: {error}")))?;

    auth_impl
        .0
        .complete(session)
        .await
        .map_err(|error| AppError::Minecraft(format!("Minecraft oturumu acilamadi: {error}")))
}

/// Microsoft giris sayfasini uygulama icinde bir pencerede acar.
/// Boylece kullanici tarayici degistirmeden giris yapar.
#[tauri::command]
pub async fn auth_open_window(app: AppHandle, url: String) -> Result<(), AppError> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| AppError::Other("Gecersiz giris adresi".to_string()))?;

    if parsed.scheme() != "https" {
        return Err(AppError::Other("Giris adresi https olmali".to_string()));
    }

    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    let allowed = ["microsoft.com", "live.com", "microsoftonline.com", "ely.by"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));

    if !allowed {
        return Err(AppError::Other(format!(
            "Bu adres giris penceresinde acilamaz: {host}"
        )));
    }

    if let Some(window) = app.get_webview_window(AUTH_WINDOW) {
        let _ = window.navigate(parsed);
        let _ = window.set_focus();
        return Ok(());
    }

    let builder = tauri::WebviewWindowBuilder::new(&app, AUTH_WINDOW, tauri::WebviewUrl::External(parsed))
        .title("Fade Launcher ile oturum ac")
        .inner_size(560.0, 720.0)
        .min_inner_size(420.0, 520.0)
        .center()
        .on_navigation(move |url| {
            let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
            url.scheme() == "https"
                && ["microsoft.com", "live.com", "microsoftonline.com", "ely.by"]
                    .iter()
                    .any(|d| host == *d || host.ends_with(&format!(".{d}")))
        });

    builder
        .build()
        .map_err(|error| AppError::Other(format!("Giris penceresi acilamadi: {error}")))?;

    Ok(())
}

/// Giris penceresini kapatir (giris bitince cagrilir).
#[tauri::command]
pub fn auth_close_window(app: AppHandle) -> Result<(), AppError> {
    if let Some(window) = app.get_webview_window(AUTH_WINDOW) {
        let _ = window.close();
    }
    Ok(())
}

#[tauri::command]
pub fn accounts_microsoft_cancel(app: AppHandle, flow_id: String) -> Result<bool, AppError> {
    let cancelled = app.state::<AppState>().auth.abort(&flow_id);
    if cancelled {
        let _ = app.emit(
            MICROSOFT_EVENT,
            MicrosoftResult {
                flow_id,
                status: "cancelled".to_string(),
                account: None,
                message: "Giris iptal edildi".to_string(),
            },
        );
    }
    Ok(cancelled)
}

/// Kayitli hesabi yeniler. Microsoft icin token yenilenir.
#[tauri::command]
pub async fn accounts_refresh(
    app: AppHandle,
    id: String,
) -> Result<db::accounts::AccountSummary, AppError> {
    let (kind, client_id) = {
        let state = app.state::<AppState>();
        let summary = state
            .db
            .with_conn(|conn| db::accounts::find(conn, &id))?
            .ok_or_else(|| AppError::Other("Hesap bulunamadi".to_string()))?;
        let client = state.db.with_conn(|conn| db::accounts::client_id(conn, &id))?;
        (summary.kind, client)
    };

    let state = app.state::<AppState>();
    match kind.as_str() {
        auth::KIND_MICROSOFT => {
            auth::refresh_microsoft(&state, &id, client_id).await?;
        }
        auth::KIND_ELYBY => {
            auth::refresh_elyby(&state, &id).await?;
        }
        _ => {
            return Err(AppError::Other(
                "Cevrimdisi hesap icin yenileme gerekmiyor".to_string(),
            ));
        }
    }

    state
        .db
        .with_conn(|conn| db::accounts::find(conn, &id))?
        .ok_or_else(|| AppError::Other("Hesap bulunamadi".to_string()))
}

#[tauri::command]
pub fn accounts_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<db::accounts::AccountSummary>, AppError> {
    // Eski Ely.by kayitlarinda skin adresi eksik/bozuk olabilir; guncel dogrudan adrese cevir.
    let mut list = state.db.with_conn(db::accounts::list)?;
    for account in &mut list {
        if account.kind == auth::KIND_ELYBY {
            let skin = format!("https://skinsystem.ely.by/skins/{}.png", account.name);
            if account.skin_url.as_deref() != Some(skin.as_str()) {
                let _ = state
                    .db
                    .with_conn(|conn| db::accounts::update_skin_url(conn, &account.id, Some(&skin)));
                account.skin_url = Some(skin);
            }
        }
    }
    Ok(list)
}

/// Cevrimdisi hesap ekler. UUID ad ile deterministik olarak uretilir.
#[tauri::command]
pub fn accounts_offline_add(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<db::accounts::AccountSummary, AppError> {
    let account = auth::offline_account(&name)?;
    let id = auth::new_id();
    auth::store(&state, &id, auth::KIND_OFFLINE, &account, None, None)
}

/// Ely.by girisi. Sifre yalnizca bu istekte kullanilir, saklanmaz.
#[tauri::command]
pub async fn accounts_elyby_login(
    state: tauri::State<'_, AppState>,
    username: String,
    password: String,
) -> Result<db::accounts::AccountSummary, AppError> {
    let (account, skin) = auth::elyby_login(&state, &username, &password).await?;
    let id = auth::new_id();
    auth::store(
        &state,
        &id,
        auth::KIND_ELYBY,
        &account,
        None,
        skin.as_deref(),
    )
}

#[tauri::command]
pub fn accounts_set_default(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    state.db.with_conn(|conn| db::accounts::set_default(conn, &id))
}

#[tauri::command]
pub fn accounts_delete(state: tauri::State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.db.with_conn(|conn| db::accounts::delete(conn, &id))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectorStatus {
    pub path: String,
    pub ready: bool,
    /// Oyun baslatilirken eklenecek javaagent argumani (gizli deger icermez).
    pub agent: String,
}

/// authlib-injector jar'ini indirir/dogrular ve JVM argumanlarini dondurur.
#[tauri::command]
pub async fn authlib_injector_status(
    state: tauri::State<'_, AppState>,
) -> Result<InjectorStatus, AppError> {
    let args = auth::elyby_jvm_args(&state).await?;
    let agent = args.first().cloned().unwrap_or_default();
    let path = agent
        .trim_start_matches("-javaagent:")
        .split('=')
        .next()
        .unwrap_or_default()
        .to_string();

    Ok(InjectorStatus {
        ready: std::path::Path::new(&path).is_file(),
        path,
        agent,
    })
}

