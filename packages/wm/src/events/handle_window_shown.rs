use tracing::info;
use wm_common::{DisplayState, HideMethod};
use wm_platform::NativeWindow;

use crate::{
  commands::{
    container::{set_focused_descendant, swap_with_master},
    window::manage_window,
    workspace::focus_workspace,
  },
  models::{WindowContainer, WorkspaceTarget},
  traits::{CommonGetters, WindowGetters},
  user_config::UserConfig,
  wm_state::WmState,
};

pub fn handle_window_shown(
  native_window: NativeWindow,
  state: &mut WmState,
  config: &mut UserConfig,
) -> anyhow::Result<()> {
  let found_window = state.window_from_native(&native_window);

  if let Some(window) = found_window {
    info!("Window shown: {window}");

    // Update display state if window is already managed.
    if config.value.general.hide_method != HideMethod::PlaceInCorner
      && window.display_state() == DisplayState::Showing
    {
      window.set_display_state(DisplayState::Shown);
    } else {
      state.pending_sync.queue_container_to_redraw(window);
    }
  } else {
    // If the window is not managed, manage it.
    manage_window(native_window.clone(), None, state, config)?;

    // If the new window was placed on a different workspace (e.g. via a
    // window rule), switch to that workspace and promote the window to
    // master.
    if let Some(window) = state.window_from_native(&native_window) {
      focus_new_window(&window, state, config)?;
    }
  }

  Ok(())
}

/// Focuses a newly created window's workspace if it's not the currently
/// focused workspace.
fn focus_new_window(
  window: &WindowContainer,
  state: &mut WmState,
  config: &UserConfig,
) -> anyhow::Result<()> {
  let Some(workspace) = window.workspace() else {
    return Ok(());
  };

  let focused_workspace = state
    .focused_container()
    .and_then(|container| container.workspace());

  let is_different_workspace = match &focused_workspace {
    Some(focused_workspace) => focused_workspace.id() != workspace.id(),
    None => true,
  };

  if !is_different_workspace {
    return Ok(());
  }

  focus_workspace(
    WorkspaceTarget::Name(workspace.config().name.clone()),
    state,
    config,
  )?;

  set_focused_descendant(&window.clone().into(), None);
  state.pending_sync.queue_focus_change();
  swap_with_master(state)?;

  Ok(())
}
