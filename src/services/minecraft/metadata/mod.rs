//! Minecraft version and asset metadata.
//! The metadata is untrusted input: every path is validated as a relative
//! path, every declared hash is checked for shape before it is used, and rule
//! evaluation is deterministic so the same metadata always produces the same
//! classpath on a given platform.

pub mod libraries;
pub mod merge;
pub mod rules;
#[cfg(test)]
mod tests;
pub mod types;
pub mod validate;

pub const LAUNCHER_NAME: &str = "Sparrow";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

pub use merge::{merge_inherited_version, parse_asset_index, parse_version_json};
pub use rules::{expand_arguments, rules_allow, RuleTarget};
pub use types::{
    ArgumentValue, Arguments, AssetIndex, AssetIndexRef, AssetObject, DownloadArtifact,
    JavaVersion, Library, LibraryDownload, LibraryDownloads, Logging, LoggingClient, OsRule, Rule,
    VersionArgument, VersionDownloads, VersionJson,
};
pub use validate::{
    asset_object_rel_path, asset_object_url, maven_artifact_path, validate_relative_path,
    validate_sha1, validate_url,
};
