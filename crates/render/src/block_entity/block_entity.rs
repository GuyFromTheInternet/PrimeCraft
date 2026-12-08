//! `client.renderer.tileentity.TileEntityRenderer`: what each block entity renderer draws with. Java's renderers
//! reached the textures and the font through the dispatcher; here they come in the [`Frame`], and these are the
//! binding calls the base class gave them.

use crate::entity::Frame;

/// `bindTexture(resourceName)`.
pub fn bind_texture(frame: &mut Frame<'_>, name: &str) {
    let id = frame.textures.load_texture(name);
    frame.textures.bind(frame.rs, id);
}

/// `bindBlockAtlas()`. An atlas that fails to stitch leaves what was bound.
pub fn bind_block_atlas(frame: &mut Frame<'_>) {
    if let Err(e) = frame.textures.bind_block_atlas(frame.rs) {
        tracing::warn!("cannot bind the block atlas: {e}");
    }
}
