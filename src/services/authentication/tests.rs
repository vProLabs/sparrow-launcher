use crate::services::authentication::{classify_poll, MsAuthConfig, PollOutcome};

#[test]
fn explicit_client_id_wins() {
    let cfg = MsAuthConfig::from_configured(Some("  test-client-id  "));
    assert_eq!(cfg.client_id, "test-client-id");
    assert!(cfg.is_configured());
}

#[test]
fn blank_client_id_resolves_to_a_usable_default() {
    let cfg = MsAuthConfig::from_configured(Some("   "));
    assert!(cfg.is_configured());
    assert!(!cfg.client_id.is_empty());
    assert_eq!(
        cfg.client_id,
        crate::services::authentication::DEFAULT_MS_CLIENT_ID
    );
}

#[test]
fn default_client_id_is_a_microsoft_first_party_id() {
    assert_eq!(
        crate::services::authentication::DEFAULT_MS_CLIENT_ID,
        "00000000402b5328"
    );
    assert!(
        crate::services::authentication::MS_DEVICE_CODE_URL.starts_with("https://login.live.com/")
    );
    assert!(crate::services::authentication::MS_TOKEN_URL.starts_with("https://login.live.com/"));
}

#[test]
fn browser_url_uses_the_minecraft_redirect() {
    let cfg = MsAuthConfig::from_configured(Some("00000000402b5328"));
    let url = crate::services::authentication::authorize_url(&cfg);
    assert!(url.starts_with("https://login.live.com/oauth20_authorize.srf?"));
    assert!(url.contains("client_id=00000000402b5328"));
    assert!(url.contains("response_type=code"));
    assert!(url.contains("oauth20_desktop.srf"));
    assert!(url.contains("MBI_SSL"));
}

#[test]
fn pasted_code_can_be_a_full_url() {
    let parsed = crate::services::authentication::extract_authorization_code(
        "https://login.live.com/oauth20_desktop.srf?code=M.C123ABC%2Ddef&lc=1033",
    );
    assert_eq!(parsed.as_deref(), Some("M.C123ABC-def"));
}

#[test]
fn pasted_code_can_be_a_fragment_or_bare_value() {
    assert_eq!(
        crate::services::authentication::extract_authorization_code("code=M.C999XYZ").as_deref(),
        Some("M.C999XYZ")
    );
    assert_eq!(
        crate::services::authentication::extract_authorization_code("  M.C999XYZ  ").as_deref(),
        Some("M.C999XYZ")
    );
    assert!(crate::services::authentication::extract_authorization_code("").is_none());
    assert!(crate::services::authentication::extract_authorization_code("too short").is_none());
}

#[test]
fn error_redirect_is_not_mistaken_for_a_code() {
    assert!(crate::services::authentication::extract_authorization_code(
        "https://login.live.com/oauth20_desktop.srf?error=access_denied&error_description=Denied"
    )
    .is_none());
}

#[test]
fn device_code_poll_state_machine() {
    assert!(matches!(
        classify_poll(400, r#"{"error":"authorization_pending"}"#).unwrap(),
        PollOutcome::Pending
    ));
    assert!(matches!(
        classify_poll(400, r#"{"error":"slow_down"}"#).unwrap(),
        PollOutcome::SlowDown
    ));
    assert!(classify_poll(400, r#"{"error":"authorization_declined"}"#).is_err());
    assert!(classify_poll(400, r#"{"error":"expired_token"}"#).is_err());
    assert!(classify_poll(500, "{}").is_err());
    assert!(matches!(
        classify_poll(
            200,
            r#"{"access_token":"a","refresh_token":"r","expires_in":3600}"#
        )
        .unwrap(),
        PollOutcome::Token(_)
    ));
}

#[test]
fn expired_refresh_token_maps_to_a_short_sign_in_again_message() {
    let err = crate::services::authentication::errors::oauth_error(
        400,
        r#"{"error":"invalid_grant","error_description":"The provided value for the input parameter refresh_token is not valid."}"#,
    );
    assert_eq!(
        err.to_string(),
        "auth error: Microsoft session expired. Sign in again in Accounts."
    );
}

#[test]
fn expired_session_detector_covers_wrapped_messages() {
    use crate::services::authentication::is_expired_session;
    assert!(is_expired_session(
        "auth error: Microsoft sign-in failed (HTTP 400, invalid_grant)"
    ));
    assert!(is_expired_session(
        "saved session expired: auth error: Microsoft session expired. Sign in again."
    ));
    assert!(!is_expired_session("network unreachable"));
}
