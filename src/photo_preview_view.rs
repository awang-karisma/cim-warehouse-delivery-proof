//! The Foto Masuk photo preview: one photo of the selected group, full size
//! and zoomable, so a document photographed with a Delivery can be read
//! before it is assigned. It covers the review until closed, steps through
//! the group's photos, and changes nothing on disk. The zoom math is in
//! [`crate::photo_zoom`]; the photo is decoded off the UI thread by
//! [`thumbnail::preview`].

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::thumbnail;

use crate::i18n::Message;
use crate::photo_zoom::{Extent, Zoom};
use crate::shell::Translate;

/// The preview asks to be closed.
pub struct ClosePreview;

enum Load {
    Loading,
    Failed,
    Ready {
        image: Arc<RenderImage>,
        size: Extent,
    },
}

pub struct PhotoPreview {
    /// The group's photos, in order.
    photos: Vec<PathBuf>,
    index: usize,
    load: Load,
    /// Bumped on every photo change, so a late decode of an earlier photo is
    /// dropped.
    generation: u64,
    zoom: Zoom,
    /// The viewport's bounds at the last paint.
    viewport: Rc<Cell<Bounds<Pixels>>>,
    /// Where the pointer was at the last drag step, while dragging.
    drag: Option<Point<Pixels>>,
    focus: FocusHandle,
}

impl EventEmitter<ClosePreview> for PhotoPreview {}

impl PhotoPreview {
    /// Opens on photo `index` of `photos` and takes the keyboard focus.
    pub fn new(
        photos: Vec<PathBuf>,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let handle = focus.clone();
        window.on_next_frame(move |window, cx| window.focus(&handle, cx));
        let mut preview = Self {
            index: index.min(photos.len().saturating_sub(1)),
            photos,
            load: Load::Loading,
            generation: 0,
            zoom: Zoom::Fit,
            viewport: Rc::default(),
            drag: None,
            focus,
        };
        preview.load(cx);
        preview
    }

    /// Frees the photo's texture; call before the preview goes away.
    pub fn release(&mut self, window: &mut Window) {
        if let Load::Ready { image, .. } = std::mem::replace(&mut self.load, Load::Loading) {
            window.drop_image(image).ok();
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.load = Load::Loading;
        self.zoom = Zoom::Fit;
        self.drag = None;
        let Some(path) = self.photos.get(self.index).cloned() else {
            self.load = Load::Failed;
            return;
        };
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move {
                    let mut pixels = thumbnail::preview(&path, thumbnail::PREVIEW_SIDE).ok()?;
                    let size = Extent::new(pixels.width() as f32, pixels.height() as f32);
                    // GPUI draws BGRA.
                    for pixel in pixels.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                    }
                    let image = RenderImage::new(vec![image::Frame::new(pixels)]);
                    Some((Arc::new(image), size))
                })
                .await;
            this.update(cx, |preview, cx| {
                if preview.generation != generation {
                    return;
                }
                preview.load = match decoded {
                    Some((image, size)) => Load::Ready { image, size },
                    None => Load::Failed,
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index == self.index || index >= self.photos.len() {
            return;
        }
        self.release(window);
        self.index = index;
        self.load(cx);
    }

    fn previous(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.index.checked_sub(1) {
            self.show(index, window, cx);
        }
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(self.index + 1, window, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.release(window);
        cx.emit(ClosePreview);
    }

    fn viewport_extent(&self) -> Extent {
        let size = self.viewport.get().size;
        Extent::new(f32::from(size.width), f32::from(size.height))
    }

    /// Applies a zoom change to the shown photo, if there is one.
    fn rezoom(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(Zoom, Extent, Extent) -> Zoom,
    ) {
        if let Load::Ready { size, .. } = &self.load {
            self.zoom = change(self.zoom, *size, self.viewport_extent());
            cx.notify();
        }
    }

    /// `position` (window coordinates) as a point in the viewport.
    fn in_viewport(&self, position: Point<Pixels>) -> (f32, f32) {
        let origin = self.viewport.get().origin;
        (
            f32::from(position.x - origin.x),
            f32::from(position.y - origin.y),
        )
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.close(window, cx),
            "left" => self.previous(window, cx),
            "right" => self.next(window, cx),
            "+" | "=" => self.rezoom(cx, Zoom::step_in),
            "-" => self.rezoom(cx, Zoom::step_out),
            "0" => self.rezoom(cx, |_, _, _| Zoom::Fit),
            "1" => self.rezoom(cx, Zoom::actual_size),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = matches!(self.load, Load::Ready { .. });
        let percent = match &self.load {
            Load::Ready { size, .. } => self.zoom.percent(*size, self.viewport_extent()),
            _ => 100,
        };
        let name = self
            .photos
            .get(self.index)
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let position = cx.message(
            &Message::new("preview-position")
                .arg("index", self.index + 1)
                .arg("count", self.photos.len()),
        );
        let fitted = self.zoom == Zoom::Fit;
        h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .items_center()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("preview-previous")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::ChevronLeft))
                    .tooltip(cx.t("preview-previous"))
                    .disabled(self.index == 0)
                    .on_click(cx.listener(|this, _, window, cx| this.previous(window, cx))),
            )
            .child(Label::new(position).text_sm())
            .child(
                Button::new("preview-next")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::ChevronRight))
                    .tooltip(cx.t("preview-next"))
                    .disabled(self.index + 1 >= self.photos.len())
                    .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .font_semibold()
                    .child(name),
            )
            .child(
                Button::new("preview-zoom-out")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Minus))
                    .tooltip(cx.t("preview-zoom-out"))
                    .disabled(!ready || fitted)
                    .on_click(cx.listener(|this, _, _, cx| this.rezoom(cx, Zoom::step_out))),
            )
            .child(
                div()
                    .w(px(48.))
                    .text_center()
                    .text_sm()
                    .child(format!("{percent}%")),
            )
            .child(
                Button::new("preview-zoom-in")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .tooltip(cx.t("preview-zoom-in"))
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.rezoom(cx, Zoom::step_in))),
            )
            .child(
                Button::new("preview-fit")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Maximize))
                    .label(cx.t("preview-fit"))
                    .disabled(!ready || fitted)
                    .on_click(cx.listener(|this, _, _, cx| this.rezoom(cx, |_, _, _| Zoom::Fit))),
            )
            .child(
                Button::new("preview-actual")
                    .ghost()
                    .small()
                    .label("100%")
                    .tooltip(cx.t("preview-actual-size"))
                    .disabled(!ready || percent == 100)
                    .on_click(cx.listener(|this, _, _, cx| this.rezoom(cx, Zoom::actual_size))),
            )
            .child(
                Button::new("preview-close")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Close))
                    .label(cx.t("preview-close"))
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
    }

    fn picture(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let (image, size) = match &self.load {
            Load::Loading => {
                return Label::new(cx.t("preview-loading"))
                    .text_color(muted)
                    .into_any_element();
            }
            Load::Failed => {
                return v_flex()
                    .items_center()
                    .gap_1()
                    .child(Icon::new(IconName::TriangleAlert).text_color(muted))
                    .child(Label::new(cx.t("intake-thumbnail-failed")).text_color(muted))
                    .into_any_element();
            }
            Load::Ready { image, size } => (image.clone(), *size),
        };
        let viewport = self.viewport_extent();
        if viewport.width <= 0. || viewport.height <= 0. {
            // Not measured yet: the next frame knows the viewport.
            return div().into_any_element();
        }
        let placement = self.zoom.placement(size, viewport);
        img(image)
            .absolute()
            .left(px(placement.x))
            .top(px(placement.y))
            .w(px(placement.width))
            .h(px(placement.height))
            .into_any_element()
    }
}

impl Render for PhotoPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let measured = self.viewport.clone();
        let zoomed = !matches!(self.zoom, Zoom::Fit);
        let cursor = if self.drag.is_some() {
            CursorStyle::ClosedHand
        } else if zoomed {
            CursorStyle::OpenHand
        } else {
            CursorStyle::Arrow
        };
        let viewport = div()
            .id("preview-viewport")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().muted)
            .cursor(cursor)
            .child(
                canvas(
                    move |bounds, window, _| {
                        if measured.get() != bounds {
                            measured.set(bounds);
                            window.refresh();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(self.picture(cx))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let delta = event.delta.pixel_delta(window.line_height());
                let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                if event.modifiers.control || event.modifiers.platform {
                    let anchor = this.in_viewport(event.position);
                    this.rezoom(cx, |zoom, photo, view| zoom.wheel(dy, anchor, photo, view));
                } else {
                    this.rezoom(cx, |zoom, photo, view| zoom.pan(dx, dy, photo, view));
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    if event.click_count >= 2 {
                        // A double-click zooms to 100% there, or back to fit.
                        let anchor = this.in_viewport(event.position);
                        this.rezoom(cx, |zoom, photo, view| match zoom {
                            Zoom::Fit => zoom.zoom_to(1., anchor, photo, view),
                            Zoom::Free { .. } => Zoom::Fit,
                        });
                    } else if !matches!(this.zoom, Zoom::Fit) {
                        this.drag = Some(event.position);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let Some(last) = this.drag else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                    cx.notify();
                    return;
                }
                let (dx, dy) = (
                    f32::from(event.position.x - last.x),
                    f32::from(event.position.y - last.y),
                );
                this.drag = Some(event.position);
                this.rezoom(cx, |zoom, photo, view| zoom.pan(dx, dy, photo, view));
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.drag = None;
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.drag = None;
                    cx.notify();
                }),
            );
        v_flex()
            .id("photo-preview")
            .key_context("PhotoPreview")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .bg(cx.theme().background)
            .occlude()
            .child(self.toolbar(cx))
            .child(viewport)
            .child(
                div()
                    .px_4()
                    .py_1()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(cx.t("preview-hint")),
            )
    }
}
