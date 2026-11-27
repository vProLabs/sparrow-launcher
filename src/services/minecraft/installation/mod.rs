//! Game file installation with verification and native extraction.

pub mod download;
pub mod extract;
pub mod fabric;
pub mod forge;
pub mod install;
pub mod tasks;
#[cfg(test)]
mod tests;

pub use extract::{extract_zip_safe, staging_dir_for, sweep_stale_staging};
pub use install::{install_version, install_version_with_loader, missing_install_files};
pub use tasks::InstallSummary;
