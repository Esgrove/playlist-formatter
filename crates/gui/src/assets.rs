//! The images that the app embeds: the default icons of the components, and the ones only the toolbar uses.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(ToolbarIcons, [Save, Download]);

/// All embedded images.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = ToolbarIcons.load(path)?;
        icon.map_or_else(|| gpui_kit::assets::Assets.load(path), |icon| Ok(Some(icon)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ToolbarIcons.list(path)?);
        Ok(paths)
    }
}
