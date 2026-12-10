//! Renders ClipSync's shared icon outlines as GPUI SVG assets.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

#[path = "../../clipsync-desktop/src/icon_paths.rs"]
mod icon_paths;

pub use icon_paths::Icon;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = match path {
            "icons/circle-x.svg" | "icons/close.svg" => Some(Icon::Close),
            _ => icon_paths::ALL
                .iter()
                .copied()
                .find(|icon| icon.asset_path() == path),
        };

        Ok(icon.map(|icon| {
            Cow::Owned(
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{}"/></svg>"#,
                    icon.path()
                )
                .into_bytes(),
            )
        }))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(icon_paths::ALL
            .iter()
            .map(|icon| icon.asset_path())
            .filter(|asset| asset.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

pub fn icon(icon: Icon) -> gpui_component::Icon {
    gpui_component::Icon::default().path(icon.asset_path())
}
