use std::cell::RefCell;
use std::rc::Rc;

pub type SharedState = Rc<RefCell<crate::app::state::AppState>>;
pub type EventSender = windui::prelude::Sender<crate::app::events::AppEvent>;
