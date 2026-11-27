use crate::ui::shell::SharedState;
use std::rc::Rc;

pub(super) fn remove_instance(state: &SharedState, id: &str, refresh_cb: &Rc<dyn Fn()>) {
    let mut s = state.borrow_mut();
    // Launcher removal only: do not delete instance game dir/user data automatically.
    s.instances.retain(|i| i.id.0 != id);
    // Keep history consistent with the removed referent.
    s.launch_history.retain(|r| r.instance_id.0 != id);
    if let Err(e) = s.save() {
        s.notify(format!("Failed to save instance removal: {e}"));
    }
    drop(s);
    refresh_cb();
}

pub(super) fn open_instance_folder(state: &SharedState, id: &str) {
    let dir = state
        .borrow()
        .instances
        .iter()
        .find(|i| i.id.0 == id)
        .map(|i| i.game_dir.clone());
    match dir {
        Some(game_dir) => {
            if let Err(e) = crate::platform::browser::open_path(&game_dir) {
                state
                    .borrow_mut()
                    .notify(format!("Could not open instance folder: {e}"));
            }
        }
        None => {
            state.borrow_mut().notify("Instance not found.".to_string());
        }
    }
}

pub(super) fn duplicate_instance(state: &SharedState, id: &str, refresh_cb: &Rc<dyn Fn()>) {
    use crate::domain::id::{new_id, now_ms};
    let mut s = state.borrow_mut();
    let Some(src) = s.instances.iter().find(|i| i.id.0 == id).cloned() else {
        return;
    };
    let new_id_val = new_id("inst");
    let game_dir = s
        .paths
        .instances_dir
        .join(&new_id_val)
        .to_string_lossy()
        .to_string();
    if let Err(e) = std::fs::create_dir_all(&game_dir) {
        s.notify(format!("Failed to create instance dir: {e}"));
        drop(s);
        refresh_cb();
        return;
    }
    s.instances.push(crate::domain::instance::Instance {
        id: crate::domain::InstanceId(new_id_val),
        name: format!("{} (Copy)", src.name),
        game_install_id: src.game_install_id,
        game_dir,
        java_path: src.java_path,
        jvm_args: src.jvm_args,
        last_launched_at_ms: None,
        created_at_ms: now_ms(),
        state: crate::domain::instance::InstanceState::Ready,
    });
    if let Err(e) = s.save() {
        s.notify(format!("Failed to save duplicated instance: {e}"));
    }
    drop(s);
    refresh_cb();
}
