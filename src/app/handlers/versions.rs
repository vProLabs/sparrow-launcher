use super::SharedState;
use crate::app::events::AppEvent;

pub(super) fn handle_versions(state: &SharedState, event: AppEvent) {
    match event {
        AppEvent::VersionsLoaded { versions } => {
            let mut st = state.borrow_mut();
            st.available_versions = versions;
            st.versions_loading = false;
            st.notify("Version manifest loaded.");
        }
        AppEvent::VersionsLoadFailed { error } => {
            eprintln!("[versions] {error}");
            let mut st = state.borrow_mut();
            st.versions_loading = false;
            st.notify(format!("Version load failed: {error}"));
        }
        AppEvent::LoaderVersionsLoaded {
            loader,
            mc_version,
            versions,
        } => {
            let mut st = state.borrow_mut();
            let key = format!("{mc_version}|{loader}");
            st.loader_versions.insert(key.clone(), versions);
            st.loader_versions_loading.remove(&key);
            st.notify(format!("Loaded {loader} versions for {mc_version}."));
        }
        AppEvent::LoaderVersionsLoadFailed {
            loader,
            mc_version,
            error,
        } => {
            eprintln!("[loader {loader} {mc_version}] {error}");
            let mut st = state.borrow_mut();
            st.loader_versions_loading
                .remove(&format!("{mc_version}|{loader}"));
            st.notify(format!(
                "{loader} versions for {mc_version} failed: {error}"
            ));
        }
        AppEvent::JavaDetected {
            major,
            path,
            version_line,
        } => {
            let mut st = state.borrow_mut();
            st.config.java_path = Some(path);
            match st.save() {
                Ok(()) => st.notify(format!("Detected Java {major}: {version_line}")),
                Err(e) => st.notify(format!("Detected Java {major}, but save failed: {e}")),
            }
        }
        AppEvent::JavaDetectFailed { major, error } => {
            state
                .borrow_mut()
                .notify(format!("Java {major} not found: {error}"));
        }
        _ => {}
    }
}
