//! Asynchronously decodes bounded images for backgrounds, thumbnails, and previews.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Asset, ImageCacheError, Img, RenderImage, img};
use image::{Frame, ImageReader};

#[derive(Clone, Hash)]
struct Source {
    path: PathBuf,
    max_side: u32,
}

struct Picture;

impl Asset for Picture {
    type Source = Source;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(source: Source, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let mut reader = ImageReader::open(source.path)?.with_guessed_format()?;
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(128 * 1024 * 1024);
            reader.limits(limits);
            let decoded = reader.decode()?;
            let mut pixels = if decoded.width().max(decoded.height()) > source.max_side {
                decoded
                    .thumbnail(source.max_side, source.max_side)
                    .into_rgba8()
            } else {
                decoded.into_rgba8()
            };
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }

            Ok(Arc::new(RenderImage::new([Frame::new(pixels)])))
        }
    }
}

pub fn picture(path: &str, max_side: u32) -> Img {
    let source = Source {
        path: path.into(),
        max_side,
    };
    img(move |window: &mut gpui::Window, cx: &mut App| window.use_asset::<Picture>(&source, cx))
}

pub fn forget(path: &str, max_side: u32, cx: &mut App) {
    cx.remove_asset::<Picture>(&Source {
        path: path.into(),
        max_side,
    });
}
