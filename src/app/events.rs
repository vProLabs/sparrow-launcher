//! Application events sent from background workers to UI.

#[derive(Debug, Clone)]
pub enum AppEvent {
    Toast {
        message: String,
    },
    DownloadProgress {
        task_id: String,
        downloaded: u64,
        total: Option<u64>,
    },
    DownloadFinished {
        task_id: String,
        success: bool,
        error: Option<String>,
    },
    InstallProgress {
        install_id: String,
        stage: String,
        progress: f32,
    },
    InstallFinished {
        install_id: String,
        success: bool,
        message: String,
    },
    LaunchStarted {
        instance_id: String,
        started_at_ms: i64,
    },
    LaunchExited {
        instance_id: String,
        started_at_ms: i64,
        exit_code: Option<i32>,
        error: Option<String>,
    },
    /// The launch never reached the spawn call (missing install, auth failure,
    /// bad metadata). No history record is written.
    LaunchAborted {
        instance_id: String,
        error: String,
    },
    AuthChanged,
    AuthSuccess {
        account_id: String,
        username: String,
        uuid: Option<String>,
        xuid: Option<String>,
        entitled: bool,
        skin_path: Option<String>,
    },
    InstancesChanged,
    VersionsLoaded {
        versions: Vec<(String, String, String)>,
    }, // (id, type, url)
    VersionsLoadFailed {
        error: String,
    },
    LoaderVersionsLoaded {
        loader: String,
        mc_version: String,
        versions: Vec<(String, String)>, // (version, channel)
    },
    LoaderVersionsLoadFailed {
        loader: String,
        mc_version: String,
        error: String,
    },
    JavaDetected {
        major: u32,
        path: String,
        version_line: String,
    },
    JavaDetectFailed {
        major: u32,
        error: String,
    },
    AuthRefreshed {
        account_id: String,
        username: String,
        uuid: Option<String>,
        xuid: Option<String>,
        entitled: bool,
        skin_path: Option<String>,
    },
    AuthRefreshFailed {
        account_id: String,
        error: String,
    },
    /// A notification banner in the top overlay was dismissed via its close
    /// button.
    DismissNotification {
        id: u64,
    },
    /// The Microsoft device-code flow produced a code: show the focused
    /// sign-in modal with the code and instructions.
    MsSignInCode {
        verification_uri: String,
        user_code: String,
        expires_in: u64,
    },
    /// The device-code flow moved to exchanging the approved code for tokens.
    MsSignInExchanging,
    /// The device-code flow failed: show the error inside the modal and as a
    /// notification.
    MsSignInFailed {
        error: String,
    },
    /// The device-code flow was cancelled or timed out.
    MsSignInCancelled {
        reason: String,
    },
    /// Close the Microsoft sign-in modal (Cancel button, ESC, or completion).
    DismissMsSignIn,
    /// A refresh token was successfully removed from secure storage; clear the
    /// persisted pending-deletion marker for this account.
    TokenDeletionSucceeded {
        account_id: String,
    },
}
