#![allow(unused)]

use std::path::Path;

use crate::{
    engine::assets::AssetError,
    game::{config::parser::ConfigLines, file_system::FileSystem, globals},
};

mod character_profiles;
pub mod help_window_defs;
mod image_defs;
mod inventory_object_profiles;
mod model_lods;
mod mtf;
mod object_templates;
pub mod parser;
mod planning_objectives;
mod terrain_mapping;
pub mod window_base;

pub use image_defs::*;
pub use model_lods::*;
pub use mtf::*;
pub use object_templates::*;
pub use planning_objectives::*;
pub use terrain_mapping::*;

/// Loads loose and archived profile files in deterministic order for duplicate resolution.
fn load_profile_directory(
    files: &FileSystem,
    directory: &str,
    mut load: impl FnMut(ConfigLines) -> Result<(), String>,
) -> Result<(), AssetError> {
    let mut paths: Vec<_> = files
        .dir(directory)?
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
        })
        .collect();
    paths.sort();
    for path in paths {
        let _span = tracing::warn_span!("profiles", file = %path.display()).entered();
        let bytes = files.load(&path)?;
        let lines = ConfigLines::parse(&String::from_utf8_lossy(&bytes));
        load(lines).map_err(|message| AssetError::custom(&path, message))?;
    }
    Ok(())
}

pub fn load_config<C: From<ConfigLines>>(path: impl AsRef<Path>) -> Result<C, AssetError> {
    let data = globals::file_system().load(path)?;
    let text = String::from_utf8_lossy(&data);
    let config_lines = ConfigLines::parse(&text);
    Ok(C::from(config_lines))
}
