use super::{AppState, InstallProgressView, MAX_LAUNCH_HISTORY};
use crate::domain::account::Account;
use crate::domain::instance::{Instance, LaunchRecord};
use crate::domain::InstanceId;

impl AppState {
    pub fn active_account(&self) -> Option<&Account> {
        let id = self.config.active_account_id.as_ref()?;
        self.accounts.iter().find(|a| &a.id.0 == id)
    }

    pub fn recent_launches(&self, limit: usize) -> Vec<&LaunchRecord> {
        let mut ok: Vec<&LaunchRecord> = self.launch_history.iter().filter(|r| r.success).collect();
        ok.sort_by_key(|a| std::cmp::Reverse(a.started_at_ms));
        ok.truncate(limit);
        ok
    }

    /// Instances ordered by total successful launches, then recency. Used by Home.
    /// Never-played instances are excluded so the Home empty state is reachable
    /// and "TOP PLAYED" never advertises a game that has not been played.
    pub fn top_played_instances(&self, limit: usize) -> Vec<&Instance> {
        let mut counts: Vec<(&Instance, usize, i64)> = self
            .instances
            .iter()
            .filter_map(|i| {
                let count = self
                    .launch_history
                    .iter()
                    .filter(|r| r.success && r.instance_id == i.id)
                    .count();
                (count > 0).then_some((i, count, i.last_launched_at_ms.unwrap_or(0)))
            })
            .collect();
        counts
            .sort_by_key(|(_, count, last)| (std::cmp::Reverse(*count), std::cmp::Reverse(*last)));
        counts.into_iter().take(limit).map(|(i, _, _)| i).collect()
    }

    /// Append a launch record, prune the oldest, and cap the file size.
    pub fn push_launch_record(&mut self, record: LaunchRecord) {
        self.launch_history.push(record);
        self.launch_history
            .sort_by_key(|r| std::cmp::Reverse(r.started_at_ms));
        self.launch_history.truncate(MAX_LAUNCH_HISTORY);
    }

    /// Record a launch attempt before the game process is spawned. The row is
    /// deliberately not a success yet, so Home ignores it until it finishes,
    /// but it survives a launcher crash while the game is running.
    pub fn start_launch_record(&mut self, instance_id: &InstanceId, started_at_ms: i64) {
        self.push_launch_record(LaunchRecord {
            instance_id: instance_id.clone(),
            started_at_ms,
            ended_at_ms: None,
            success: false,
            exit_code: None,
            error_summary: None,
        });
    }

    /// Finalize the in-progress row for this exact launch attempt. Returns false
    /// when it was already finalized, which makes duplicate exit events a no-op.
    pub fn finish_launch_record(
        &mut self,
        instance_id: &InstanceId,
        started_at_ms: i64,
        success: bool,
        exit_code: Option<i32>,
        error_summary: Option<String>,
    ) -> bool {
        if let Some(record) = self
            .launch_history
            .iter_mut()
            .find(|r| r.instance_id == *instance_id && r.started_at_ms == started_at_ms)
        {
            if record.ended_at_ms.is_some() {
                return false;
            }
            record.ended_at_ms = Some(crate::domain::id::now_ms());
            record.success = success;
            record.exit_code = exit_code;
            record.error_summary = error_summary;
            return true;
        }
        self.push_launch_record(LaunchRecord {
            instance_id: instance_id.clone(),
            started_at_ms,
            ended_at_ms: Some(crate::domain::id::now_ms()),
            success,
            exit_code,
            error_summary,
        });
        true
    }

    pub fn is_launching(&self, instance_id: &str) -> bool {
        self.launching_instances.iter().any(|id| id == instance_id)
    }

    pub fn mark_launching(&mut self, instance_id: &str) {
        if !self.is_launching(instance_id) {
            self.launching_instances.push(instance_id.to_string());
        }
    }

    pub fn clear_launching(&mut self, instance_id: &str) {
        self.launching_instances.retain(|id| id != instance_id);
    }

    pub fn set_install_progress(&mut self, install_id: &str, stage: String, progress: f32) {
        self.install_progress.insert(
            install_id.to_string(),
            InstallProgressView {
                stage,
                progress: progress.clamp(0.0, 1.0),
            },
        );
    }

    pub fn clear_install_progress(&mut self, install_id: &str) {
        self.install_progress.remove(install_id);
    }
}
