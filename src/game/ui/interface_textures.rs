use std::path::PathBuf;

use crate::{
    engine::{assets::AssetError, storage::Handle},
    game::{
        assets::{
            images::Images,
            sprites::{Sprite3d, Sprites},
        },
        render::textures::{Texture, Textures},
    },
};

pub struct InterfaceTextures {
    pub window_motif_texture: Handle<Texture>,
    pub button_motif_texture: Handle<Texture>,
    pub topbar_motif_texture: Handle<Texture>,

    pub sprites: [Option<Handle<Sprite3d>>; Self::SPRITE_COUNT],
}

impl InterfaceTextures {
    const SPRITE_COUNT: usize = 20;

    pub fn new(
        images: &Images,
        textures: &Textures,
        sprites: &Sprites,
    ) -> Result<Self, AssetError> {
        let window_motif_image = images.load(
            PathBuf::from("textures")
                .join("interface")
                .join("window_motif.bmp"),
        )?;
        let window_motif_texture = textures.create_from_image(window_motif_image).unwrap();

        let button_motif_image = images.load(
            PathBuf::from("textures")
                .join("interface")
                .join("button_motif.bmp"),
        )?;
        let button_motif_texture = textures.create_from_image(button_motif_image).unwrap();

        let topbar_motif_image = images.load(
            PathBuf::from("textures")
                .join("interface")
                .join("topbar_motif.bmp"),
        )?;
        let topbar_motif_texture = textures.create_from_image(topbar_motif_image).unwrap();

        let sprites = std::array::from_fn(|i| {
            let name = if i == 0 {
                "merc_panel".to_string()
            } else {
                format!("interface_elements_{i}")
            };
            sprites.get_handle_by_name(&name)
        });

        Ok(Self {
            window_motif_texture,
            button_motif_texture,
            topbar_motif_texture,
            sprites,
        })
    }

    #[inline]
    pub fn sprite(&self, index: usize) -> Option<Handle<Sprite3d>> {
        *self.sprites.get(index)?
    }
}
