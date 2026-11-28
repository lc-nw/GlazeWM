use ambassador::delegatable_trait;
use wm_platform::Rect;

use super::{CommonGetters, TilingSizeGetters};
use crate::models::{DirectionContainer, Workspace};

#[delegatable_trait]
pub trait PositionGetters {
  fn to_rect(&self) -> anyhow::Result<Rect>;
}

/// Calculates the rect for a tiling container that is a direct child of a
/// master-stack workspace.
///
/// The first tiling child is the master window and takes up the full
/// height on the left. The remaining children are placed in a vertical
/// stack on the right. A workspace with a single tiling window is filled
/// entirely by that window.
#[allow(
  clippy::cast_precision_loss,
  clippy::cast_possible_truncation,
  clippy::cast_possible_wrap,
  clippy::cast_sign_loss
)]
pub fn master_stack_rect(
  container: &impl TilingSizeGetters,
  parent: &DirectionContainer,
  parent_rect: Rect,
  workspace: &Workspace,
) -> anyhow::Result<Rect> {
  let tiling_children = parent.tiling_children().collect::<Vec<_>>();

  let tiling_index = tiling_children
    .iter()
    .position(|child| child.id() == container.id())
    .unwrap_or(0);

  // A single tiling window takes up the full workspace.
  if tiling_children.len() == 1 {
    return Ok(parent_rect);
  }

  let ratio = workspace.config().master_ratio.clamp(0.05, 0.95);
  let master_width = (parent_rect.width() as f32 * ratio).round() as i32;

  if tiling_index == 0 {
    return Ok(Rect::from_xy(
      parent_rect.x(),
      parent_rect.y(),
      master_width,
      parent_rect.height(),
    ));
  }

  let (horizontal_gap, vertical_gap) = container.inner_gaps()?;
  let stack_count = tiling_children.len() - 1;
  let stack_index = tiling_index - 1;

  let stack_count_i32 = stack_count as i32;
  let available_height =
    parent_rect.height() - vertical_gap * (stack_count_i32 - 1);
  let slot_height = available_height / stack_count_i32;

  let mut x = parent_rect.x() + master_width + horizontal_gap;
  let mut width = parent_rect.width() - master_width - horizontal_gap;
  let mut y =
    parent_rect.y() + (slot_height + vertical_gap) * (stack_index as i32);
  let mut height = if stack_index + 1 == stack_count {
    parent_rect.y() + parent_rect.height() - y
  } else {
    slot_height
  };

  // A focused non-master window gets an extra margin so that the focused
  // window can be identified at a glance.
  if container.has_focus(None) {
    let (margin_x, margin_y) = container.focused_window_margin()?;

    x += margin_x;
    y += margin_y;
    width = (width - margin_x * 2).max(1);
    height = (height - margin_y * 2).max(1);
  }

  Ok(Rect::from_xy(x, y, width, height))
}

/// Implements the `PositionGetters` trait for tiling containers that can
/// be resized. This is used by `SplitContainer` and `TilingWindow`.
///
/// Expects that the struct has a wrapping `RefCell` containing a struct
/// with an `id` and a `parent` field.
#[macro_export]
macro_rules! impl_position_getters_as_resizable {
  ($struct_name:ident) => {
    impl PositionGetters for $struct_name {
      fn to_rect(&self) -> anyhow::Result<Rect> {
        let parent = self
          .parent()
          .and_then(|parent| parent.as_direction_container().ok())
          .context("Parent does not have a tiling direction.")?;

        let parent_rect = parent.to_rect()?;

        // dwm-style master-stack layout: the first tiling child is the
        // master window on the left, and the remaining children are
        // stacked vertically on the right.
        if let Some(workspace) = parent.as_workspace() {
          if workspace.is_master_stack() {
            return $crate::traits::master_stack_rect(
              self,
              &parent,
              parent_rect,
              workspace,
            );
          }
        }

        let (horizontal_gap, vertical_gap) = self.inner_gaps()?;
        let inner_gap = match parent.tiling_direction() {
          TilingDirection::Vertical => vertical_gap,
          TilingDirection::Horizontal => horizontal_gap,
        };

        #[allow(
          clippy::cast_precision_loss,
          clippy::cast_possible_truncation,
          clippy::cast_possible_wrap
        )]
        let (width, height) = match parent.tiling_direction() {
          TilingDirection::Vertical => {
            let available_height = parent_rect.height()
              - inner_gap * self.tiling_siblings().count() as i32;

            let height =
              (self.tiling_size() * available_height as f32) as i32;

            (parent_rect.width(), height)
          }
          TilingDirection::Horizontal => {
            let available_width = parent_rect.width()
              - inner_gap * self.tiling_siblings().count() as i32;

            let width =
              (available_width as f32 * self.tiling_size()).round() as i32;

            (width, parent_rect.height())
          }
        };

        let (x, y) = {
          let mut prev_siblings = self
            .prev_siblings()
            .filter_map(|sibling| sibling.as_tiling_container().ok());

          match prev_siblings.next() {
            None => (parent_rect.x(), parent_rect.y()),
            Some(sibling) => {
              let sibling_rect = sibling.to_rect()?;

              match parent.tiling_direction() {
                TilingDirection::Vertical => (
                  parent_rect.x(),
                  sibling_rect.y() + sibling_rect.height() + inner_gap,
                ),
                TilingDirection::Horizontal => (
                  sibling_rect.x() + sibling_rect.width() + inner_gap,
                  parent_rect.y(),
                ),
              }
            }
          }
        };

        Ok(Rect::from_xy(x, y, width, height))
      }
    }
  };
}
