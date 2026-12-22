use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use block2::RcBlock;
use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::command::CommandItem;
use gpui_kit::component::searchable_list::SearchableListItem as _;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Asset, Image, ImageFormat, RenderImage, SharedString, img};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::Bool;
use objc2_app_kit::{NSBundleImageExtension as _, NSImage, NSWorkspace};
use objc2_foundation::{NSBundle, NSSize, NSString, ns_string};

use crate::catalog::InstalledApp;

pub fn item(app: &InstalledApp, query: Rc<RefCell<String>>) -> CommandItem {
    let label = SharedString::from(app.name().to_owned());
    let path = app.path().to_owned();
    CommandItem::new().label(label.clone()).keywords(app.keywords().iter().cloned()).child(
        move |window, cx| {
            let icon = match window.use_asset::<AppIcon>(&path, cx).flatten() {
                Some(image) => img(image).size_4().flex_shrink_0().into_any_element(),
                None => Icon::new(IconName::LayoutDashboard).size_4().into_any_element(),
            };
            let row = h_flex().flex_row_dir(cx).flex_1().gap_2().child(icon);
            row.child(label.render_highlighted(&query.borrow(), window, cx))
        },
    )
}

struct AppIcon;

impl Asset for AppIcon {
    type Source = PathBuf;
    type Output = Option<Arc<RenderImage>>;

    fn load(path: PathBuf, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move { thumbnail(&path)?.to_image_data(renderer).ok() }
    }
}

fn thumbnail(path: impl AsRef<Path>) -> Option<Image> {
    const ICON_PIXELS: f64 = 48.;

    let bundle = path.as_ref().canonicalize().ok()?;
    autoreleasepool(|_| {
        let path = NSString::from_str(bundle.to_str()?);
        let icon =
            bundle_icon(&path).unwrap_or_else(|| NSWorkspace::sharedWorkspace().iconForFile(&path));
        if !icon.isValid() {
            return None;
        }
        let draw = RcBlock::new(move |rect| {
            icon.drawInRect(rect);
            Bool::YES
        });
        let thumbnail = NSImage::imageWithSize_flipped_drawingHandler(
            NSSize::new(ICON_PIXELS, ICON_PIXELS),
            false,
            &draw,
        );
        Some(Image::from_bytes(ImageFormat::Tiff, thumbnail.TIFFRepresentation()?.to_vec()))
    })
}

fn bundle_icon(path: &NSString) -> Option<Retained<NSImage>> {
    let bundle = NSBundle::bundleWithPath(path)?;
    [ns_string!("CFBundleIconName"), ns_string!("CFBundleIconFile")].into_iter().find_map(|key| {
        let value = bundle.objectForInfoDictionaryKey(key)?;
        let name = value.downcast_ref::<NSString>()?;
        bundle.imageForResource(name).filter(|image| image.isValid())
    })
}
