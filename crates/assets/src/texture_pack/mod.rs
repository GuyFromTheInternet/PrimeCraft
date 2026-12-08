//! Texture packs: the game's own look, and the zips a player puts in the game folder's `texturepacks/` (Java:
//! `client.skins`). The selected pack's files are read before the game's own when the textures are
//! ([`crate::Assets::set_texture_pack`]); the game reads the rest of its files (the font, the sky's data, the clock's
//! and compass's faces) from its own, as the Java game did.

pub mod default_texture_pack;
pub mod file_texture_pack;
pub mod texture_pack;
pub mod texture_pack_repository;
mod zip_file;

pub use default_texture_pack::DefaultTexturePack;
pub use file_texture_pack::FileTexturePack;
pub use texture_pack::TexturePack;
pub use texture_pack_repository::TexturePackRepository;
pub use zip_file::ZipFile;
