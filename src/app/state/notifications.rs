use super::AppState;

/// Transient install feedback shown in the Instances page. Never persisted:
/// after a restart an interrupted install is simply "not installed" again.
#[derive(Debug, Clone, Default)]
pub struct InstallProgressView {
    pub stage: String,
    pub progress: f32,
}

/// Transient, in-app notification shown in the top overlay. Never persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppNotification {
    pub id: u64,
    pub title: String,
    pub message: String,
    pub created_ms: i64,
    pub ttl_ms: i64,
}

impl AppNotification {
    pub fn is_expired(&self, now_ms: i64) -> bool {
        now_ms.saturating_sub(self.created_ms) >= self.ttl_ms
    }
}

/// Transient Microsoft sign-in UI state. Never persisted.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MsSignInPhase {
    RequestingCode,
    AwaitingUser,
    /// Browser flow: the user signed in at Microsoft and must paste the
    /// redirect address (or the bare code) back into the launcher.
    AwaitingBrowserCode,
    Exchanging,
    Success,
    Error,
    Cancelled,
}

/// Which Microsoft sign-in flow the modal is currently driving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MsSignInMethod {
    DeviceCode,
    Browser,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MsSignInUi {
    pub phase: MsSignInPhase,
    pub method: MsSignInMethod,
    pub verification_uri: String,
    pub user_code: String,
    pub message: String,
}

impl AppState {
    /// Maximum banners shown at once in the top overlay. Older ones are dropped
    /// so a burst of background events cannot stack over the header.
    pub const MAX_NOTIFICATIONS: usize = 3;
    /// How long a notification stays visible before it auto-dismisses.
    pub const NOTIFICATION_TTL_MS: i64 = 6000;

    /// Push a top-overlay notification and mirror it into `last_toast` (kept
    /// for tests and the eprintln log; the bottom status bar is gone).
    pub fn push_notification(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push_notification_with_ttl(title, message, Self::NOTIFICATION_TTL_MS);
    }

    pub fn push_notification_with_ttl(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        ttl_ms: i64,
    ) {
        let id = self.next_notification_id;
        self.next_notification_id = self.next_notification_id.wrapping_add(1).max(1);
        self.notifications.push(AppNotification {
            id,
            title: title.into(),
            message: message.into(),
            created_ms: crate::domain::id::now_ms(),
            ttl_ms,
        });
        while self.notifications.len() > Self::MAX_NOTIFICATIONS {
            self.notifications.remove(0);
        }
        if let Some(latest) = self.notifications.last() {
            self.last_toast = Some(format!("{}: {}", latest.title, latest.message));
        }
    }

    /// Backwards-compatible helper for call sites that used to set
    /// `last_toast` directly: keeps the text and surfaces it on top.
    pub fn notify(&mut self, message: impl Into<String>) {
        let message: String = message.into();
        self.push_notification("Sparrow", message.clone());
        // `push_notification` wrote the "title: message" form; restore the
        // exact legacy text for existing assertions.
        self.last_toast = Some(message);
    }

    pub fn dismiss_notification(&mut self, id: u64) {
        self.notifications.retain(|n| n.id != id);
    }

    /// Drop expired notifications. Returns how many were removed.
    pub fn prune_notifications(&mut self, now_ms: i64) -> usize {
        let before = self.notifications.len();
        self.notifications.retain(|n| !n.is_expired(now_ms));
        before - self.notifications.len()
    }
}
