use wm_common::WmEvent;

use crate::{
  models::Container, traits::CommonGetters, wm_state::WmState,
};

/// Swaps the focused tiling container with the master container in a
/// master-stack workspace.
///
/// This is a no-op for workspaces that don't use the master-stack layout,
/// and for non-tiling containers.
pub fn swap_with_master(state: &mut WmState) -> anyhow::Result<()> {
  let Some(focused_container) = state.focused_container() else {
    return Ok(());
  };

  let Some(workspace) = focused_container.workspace() else {
    return Ok(());
  };

  if !workspace.is_master_stack() {
    return Ok(());
  }

  // Get the container that is a direct child of the workspace and has
  // focus (i.e. the top-level container in the workspace).
  let Some(focused_toplevel) =
    focused_container.self_and_ancestors().find(|ancestor| {
      ancestor.parent() == Some(Container::Workspace(workspace.clone()))
    })
  else {
    return Ok(());
  };

  // Only tiling containers participate in the layout.
  if focused_toplevel.as_tiling_container().is_err() {
    return Ok(());
  }

  let Some(master) = workspace.tiling_children().next() else {
    return Ok(());
  };

  // The focused container is already the master window.
  if master.id() == focused_toplevel.id() {
    return Ok(());
  }

  let focused_index = focused_toplevel.index();
  let master_index = master.index();

  workspace
    .borrow_children_mut()
    .swap(focused_index, master_index);

  state
    .pending_sync
    .queue_container_to_redraw(focused_toplevel.clone())
    .queue_container_to_redraw(master.clone())
    .queue_focus_change();

  state.emit_event(WmEvent::FocusedContainerMoved {
    focused_container: focused_toplevel.to_dto()?,
  });

  Ok(())
}
