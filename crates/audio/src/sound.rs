//! `Sound`: one sound file and the name it was added under (Java: `net.minecraft.client.sound.Sound`).

use std::path::Path;
use std::sync::Arc;

/// One sound file. The Java class held a `URL`; here it is the file's path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    /// The name as the file was added, such as `step/grass1.ogg`: its path below the category folder.
    pub name: String,
    /// Where the file is. Shared, because every play hands it to the sound thread.
    pub path: Arc<Path>,
}

impl Sound {
    pub fn new(name: impl Into<String>, path: impl Into<Arc<Path>>) -> Self {
        Self { name: name.into(), path: path.into() }
    }
}
