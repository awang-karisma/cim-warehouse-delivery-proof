//! The Delivery gallery section of the detail view: a thumbnail grid of the
//! Delivery's uploaded Proof Photos as Discord holds them, with a click to
//! enlarge. Which photos exist, address refresh and missing detection live in
//! [`warehouse_delivery_proof::gallery`]; this file only loads them off the UI
//! thread and renders them. Nothing is written to disk.

use std::sync::{Arc, OnceLock};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::gallery::{GalleryPhoto, ImageCache, PhotoState};
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::DeliveryKey;

use crate::i18n::Message;
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

const THUMBNAIL: f32 = 120.;
const ENLARGED: f32 = 420.;

/// Photos downloaded this session, shared by every gallery so reopening a
/// Delivery asks Discord for nothing.
fn shared_cache() -> Arc<ImageCache> {
    static CACHE: OnceLock<Arc<ImageCache>> = OnceLock::new();
    CACHE.get_or_init(|| Arc::new(ImageCache::new())).clone()
}

/// A photo ready to draw, or known missing.
struct Shown {
    name: SharedString,
    image: Option<Arc<Image>>,
}

enum Load {
    Loading,
    Failed(Notice),
    Loaded(Vec<Shown>),
}

pub struct DeliveryGallery {
    key: DeliveryKey,
    make_engine: MakeEngine,
    load: Load,
    /// Index into the loaded photos of the enlarged one.
    selected: Option<usize>,
}

fn image_format(name: &str) -> ImageFormat {
    match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => ImageFormat::Png,
        Some("webp") => ImageFormat::Webp,
        Some("gif") => ImageFormat::Gif,
        _ => ImageFormat::Jpeg,
    }
}

impl DeliveryGallery {
    /// Builds the section and starts loading the photos.
    pub fn new(key: DeliveryKey, make_engine: MakeEngine, cx: &mut Context<Self>) -> Self {
        let mut gallery = Self {
            key,
            make_engine,
            load: Load::Loading,
            selected: None,
        };
        gallery.reload(cx);
        gallery
    }

    /// Fetches the photos again, off the UI thread.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.load = Load::Loading;
        self.selected = None;
        cx.notify();
        let make_engine = self.make_engine.clone();
        let key = self.key.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine().and_then(|engine| engine.delivery_gallery(&key, &shared_cache()))
                })
                .await;
            this.update(cx, |gallery, cx| {
                gallery.load = match result {
                    Ok(photos) => Load::Loaded(photos.into_iter().map(shown).collect()),
                    Err(error) => Load::Failed(error.notice().clone()),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn thumbnail(&self, index: usize, photo: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let frame = div()
            .id(("gallery-photo", index))
            .size(px(THUMBNAIL))
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();
        match &photo.image {
            Some(image) => frame
                .cursor_pointer()
                .child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = Some(index);
                    cx.notify();
                }))
                .into_any_element(),
            None => frame
                .flex_col()
                .gap_1()
                .child(Icon::new(IconName::TriangleAlert).text_color(cx.theme().muted_foreground))
                .child(Label::new(cx.t("gallery-missing")).text_color(cx.theme().muted_foreground))
                .into_any_element(),
        }
    }

    fn enlarged(&self, photos: &[Shown], cx: &mut Context<Self>) -> Option<AnyElement> {
        let photo = photos.get(self.selected?)?;
        let image = photo.image.clone()?;
        let caption =
            cx.message(&Message::new("gallery-enlarged").arg("name", photo.name.to_string()));
        Some(
            v_flex()
                .gap_2()
                .child(
                    h_flex().gap_3().child(Label::new(caption)).child(
                        Button::new("gallery-close")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Close))
                            .label(cx.t("gallery-close"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected = None;
                                cx.notify();
                            })),
                    ),
                )
                .child(img(image).h(px(ENLARGED)).object_fit(ObjectFit::Contain))
                .into_any_element(),
        )
    }
}

fn shown(photo: GalleryPhoto) -> Shown {
    let image = match photo.state {
        PhotoState::Ready(bytes) => Some(Arc::new(Image::from_bytes(
            image_format(&photo.file_name),
            bytes.as_ref().clone(),
        ))),
        PhotoState::Missing => None,
    };
    Shown {
        name: photo.file_name.into(),
        image,
    }
}

impl Render for DeliveryGallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let title = div().text_lg().child(cx.t("gallery-title"));
        let reload = Button::new("gallery-reload")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Redo))
            .label(cx.t("gallery-reload"))
            .on_click(cx.listener(|this, _, _, cx| this.reload(cx)));
        let header = h_flex().gap_3().child(title).child(reload);
        let body = match &self.load {
            Load::Loading => Label::new(cx.t("gallery-loading"))
                .text_color(muted)
                .into_any_element(),
            Load::Failed(notice) => v_flex()
                .gap_1()
                .child(Label::new(cx.t("gallery-error")).text_color(cx.theme().danger))
                .child(Label::new(cx.message(&Message::from(notice))).text_color(muted))
                .into_any_element(),
            Load::Loaded(photos) if photos.is_empty() => Label::new(cx.t("gallery-empty"))
                .text_color(muted)
                .into_any_element(),
            Load::Loaded(photos) => {
                let tiles: Vec<_> = photos
                    .iter()
                    .enumerate()
                    .map(|(index, photo)| self.thumbnail(index, photo, cx))
                    .collect();
                v_flex()
                    .gap_3()
                    .child(h_flex().flex_wrap().gap_2().children(tiles))
                    .children(self.enlarged(photos, cx))
                    .into_any_element()
            }
        };
        v_flex().gap_2().child(header).child(body)
    }
}
