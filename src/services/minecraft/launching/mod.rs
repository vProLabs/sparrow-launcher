//! Minecraft launch planning and process lifecycle.
//! The plan is built from verified metadata and a validated install on disk.
//! Access tokens exist only in memory and in the process argument list; they
//! are never written to state or logs by this module.

pub mod account;
pub mod args;
pub mod classpath;
pub mod plan;
pub mod process;
#[cfg(test)]
mod tests;
pub mod uuid;
pub mod version;

use std::fmt;

pub struct LaunchPlan {
    pub java_path: String,
    pub args: Vec<String>,
    pub game_dir: String,
    pub log_path: String,
}

impl fmt::Debug for LaunchPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never render the argument list: it contains the access token.
        f.debug_struct("LaunchPlan")
            .field("java_path", &self.java_path)
            .field("game_dir", &self.game_dir)
            .field("log_path", &self.log_path)
            .field("arg_count", &self.args.len())
            .finish()
    }
}

pub use account::{resolve_launch_account, LaunchAccount, ResolvedLaunchAccount};
pub use args::classpath_separator;
pub use plan::{build_launch_plan, build_launch_plan_for_target};
pub use process::{launch_plan, spawn_launch};
pub use uuid::offline_uuid;
pub use version::{asset_index_id, classpath_from_plan, load_installed_version};
