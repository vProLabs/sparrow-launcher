use crate::domain::AccountId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountKind {
    Microsoft,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    SignedOut,
    SigningIn,
    Ready,
    RefreshFailed,
    NeedsEntitlement,
    Local,
}

#[derive(Debug, Clone)]
pub struct Account {
    pub id: AccountId,
    pub kind: AccountKind,
    pub username: String,
    pub uuid: Option<String>,
    pub xuid: Option<String>,
    pub entitled: bool,
    pub skin_ref: Option<String>,
    pub last_used_ms: Option<i64>,
    pub auth_state: AuthState,
}

impl Account {
    pub fn is_authenticated(&self) -> bool {
        matches!(self.kind, AccountKind::Microsoft)
            && self.entitled
            && matches!(self.auth_state, AuthState::Ready)
    }

    pub fn is_local(&self) -> bool {
        matches!(self.kind, AccountKind::Local)
    }
}
