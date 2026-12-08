//! The pig's model, a quadruped with short legs (Java: `client.model.PigModel`).

use super::QuadrupedModel;

/// The pig: legs 6 pixels long, boxes grown by `grow` (0.5 for the saddle drawn over it).
pub fn new(grow: f32) -> QuadrupedModel {
    QuadrupedModel::new(6, grow)
}
