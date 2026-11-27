//! Domain models and validation. No windui/platform/network dependencies.

pub mod account;
pub mod download;
pub mod errors;
pub mod game;
pub mod id;
pub mod instance;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstanceId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameInstallationId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountId(pub String);
