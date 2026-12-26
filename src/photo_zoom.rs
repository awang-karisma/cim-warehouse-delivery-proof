//! The zoom and pan of the Foto Masuk photo preview, with no GPUI: how large
//! the photo is drawn and where, so a document in it can be read. Sizes and
//! positions are logical pixels; a photo's size is its pixels, so a scale of
//! 1 draws one photo pixel per logical pixel ("100%").

/// The largest scale: eight logical pixels per photo pixel.
pub const MAX_SCALE: f32 = 8.;
/// The scales the zoom buttons and keys step through.
const STEPS: [f32; 15] = [
    0.1, 0.15, 0.25, 0.33, 0.5, 0.67, 0.75, 1., 1.25, 1.5, 2., 3., 4., 6., 8.,
];
/// How much one logical pixel of Ctrl+wheel scrolling zooms by.
const WHEEL_RATE: f32 = 0.01;

/// A width and a height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub width: f32,
    pub height: f32,
}

impl Extent {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    fn is_empty(self) -> bool {
        self.width <= 0. || self.height <= 0.
    }
}

/// How the photo is shown in the preview's viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    /// The whole photo, as large as fits but never enlarged.
    Fit,
    /// `scale` logical pixels per photo pixel, the photo's top-left corner at
    /// (`x`, `y`) from the viewport's.
    Free { scale: f32, x: f32, y: f32 },
}

/// Where to draw the photo: its top-left corner from the viewport's, and its
/// drawn size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The scale that shows the whole photo, never above 1.
pub fn fit_scale(photo: Extent, viewport: Extent) -> f32 {
    if photo.is_empty() || viewport.is_empty() {
        return 1.;
    }
    (viewport.width / photo.width)
        .min(viewport.height / photo.height)
        .min(1.)
}

/// The smallest scale: a whole photo never needs to be smaller than fits.
fn min_scale(photo: Extent, viewport: Extent) -> f32 {
    fit_scale(photo, viewport).min(MAX_SCALE)
}

/// Keeps a photo of `size` on `axis`: centred when it is smaller than the
/// viewport, otherwise with no gap at either edge.
fn clamp_axis(position: f32, size: f32, viewport: f32) -> f32 {
    if size <= viewport {
        (viewport - size) / 2.
    } else {
        position.clamp(viewport - size, 0.)
    }
}

impl Zoom {
    /// The current scale.
    pub fn scale(self, photo: Extent, viewport: Extent) -> f32 {
        match self {
            Self::Fit => fit_scale(photo, viewport),
            Self::Free { scale, .. } => scale,
        }
    }

    /// The scale as a whole percentage, for the toolbar.
    pub fn percent(self, photo: Extent, viewport: Extent) -> u32 {
        (self.scale(photo, viewport) * 100.).round() as u32
    }

    /// Where to draw the photo.
    pub fn placement(self, photo: Extent, viewport: Extent) -> Placement {
        let scale = self.scale(photo, viewport);
        let (width, height) = (photo.width * scale, photo.height * scale);
        let (x, y) = match self {
            Self::Fit => (0., 0.),
            Self::Free { x, y, .. } => (x, y),
        };
        Placement {
            x: clamp_axis(x, width, viewport.width),
            y: clamp_axis(y, height, viewport.height),
            width,
            height,
        }
    }

    /// Zooms to `scale`, keeping the photo point under `anchor` (a point in
    /// the viewport) where it is. Reaching the fitting scale fits again.
    pub fn zoom_to(self, scale: f32, anchor: (f32, f32), photo: Extent, viewport: Extent) -> Self {
        if photo.is_empty() || viewport.is_empty() {
            return self;
        }
        let min = min_scale(photo, viewport);
        let scale = scale.clamp(min, MAX_SCALE.max(min));
        if scale <= min * 1.001 {
            return Self::Fit;
        }
        let old = self.placement(photo, viewport);
        let old_scale = self.scale(photo, viewport);
        // The photo pixel under the anchor stays under it.
        let photo_x = (anchor.0 - old.x) / old_scale;
        let photo_y = (anchor.1 - old.y) / old_scale;
        let zoomed = Self::Free {
            scale,
            x: anchor.0 - photo_x * scale,
            y: anchor.1 - photo_y * scale,
        };
        zoomed.settled(photo, viewport)
    }

    /// One step larger, about the viewport's centre.
    pub fn step_in(self, photo: Extent, viewport: Extent) -> Self {
        let current = self.scale(photo, viewport);
        let next = STEPS
            .iter()
            .copied()
            .find(|step| *step > current * 1.01)
            .unwrap_or(MAX_SCALE);
        self.zoom_to(next, centre(viewport), photo, viewport)
    }

    /// One step smaller, about the viewport's centre.
    pub fn step_out(self, photo: Extent, viewport: Extent) -> Self {
        let current = self.scale(photo, viewport);
        let next = STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < current / 1.01)
            .unwrap_or(0.);
        self.zoom_to(next, centre(viewport), photo, viewport)
    }

    /// One photo pixel per logical pixel, about the viewport's centre.
    pub fn actual_size(self, photo: Extent, viewport: Extent) -> Self {
        self.zoom_to(1., centre(viewport), photo, viewport)
    }

    /// Ctrl+wheel: `delta_y` logical pixels of scrolling (positive is up,
    /// which zooms in) about the pointer at `anchor`.
    pub fn wheel(self, delta_y: f32, anchor: (f32, f32), photo: Extent, viewport: Extent) -> Self {
        let scale = self.scale(photo, viewport) * (delta_y * WHEEL_RATE).exp();
        self.zoom_to(scale, anchor, photo, viewport)
    }

    /// Moves the photo by (`dx`, `dy`), as a drag or a plain wheel does. A
    /// fitted photo has nowhere to move.
    pub fn pan(self, dx: f32, dy: f32, photo: Extent, viewport: Extent) -> Self {
        match self {
            Self::Fit => Self::Fit,
            Self::Free { scale, x, y } => Self::Free {
                scale,
                x: x + dx,
                y: y + dy,
            }
            .settled(photo, viewport),
        }
    }

    /// The same zoom with its position kept inside the viewport.
    fn settled(self, photo: Extent, viewport: Extent) -> Self {
        match self {
            Self::Fit => Self::Fit,
            Self::Free { scale, .. } => {
                let placement = self.placement(photo, viewport);
                Self::Free {
                    scale,
                    x: placement.x,
                    y: placement.y,
                }
            }
        }
    }
}

fn centre(viewport: Extent) -> (f32, f32) {
    (viewport.width / 2., viewport.height / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTO: Extent = Extent {
        width: 4000.,
        height: 3000.,
    };
    const VIEW: Extent = Extent {
        width: 800.,
        height: 600.,
    };

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn fit_shows_the_whole_photo_centred_and_never_enlarges() {
        assert!(close(fit_scale(PHOTO, VIEW), 0.2));
        let placement = Zoom::Fit.placement(PHOTO, Extent::new(1000., 600.));
        assert!(close(placement.width, 800.) && close(placement.height, 600.));
        assert!(close(placement.x, 100.) && close(placement.y, 0.));
        let small = Extent::new(200., 100.);
        assert!(close(fit_scale(small, VIEW), 1.));
        assert_eq!(Zoom::Fit.percent(small, VIEW), 100);
    }

    #[test]
    fn stepping_in_goes_through_the_steps_and_stops_at_the_largest() {
        let zoom = Zoom::Fit.step_in(PHOTO, VIEW);
        assert_eq!(zoom.percent(PHOTO, VIEW), 25);
        let mut zoom = zoom;
        for _ in 0..30 {
            zoom = zoom.step_in(PHOTO, VIEW);
        }
        assert_eq!(zoom.percent(PHOTO, VIEW), 800);
    }

    #[test]
    fn stepping_out_ends_at_fit() {
        let zoom = Zoom::Fit.actual_size(PHOTO, VIEW);
        assert_eq!(zoom.percent(PHOTO, VIEW), 100);
        let zoom = zoom.step_out(PHOTO, VIEW);
        assert_eq!(zoom.percent(PHOTO, VIEW), 75);
        let mut zoom = zoom;
        for _ in 0..30 {
            zoom = zoom.step_out(PHOTO, VIEW);
        }
        assert_eq!(zoom, Zoom::Fit);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        // At fit, (400, 300) is photo pixel (2000, 1500); (200, 150) is (1000, 750).
        let zoom = Zoom::Fit.zoom_to(1., (200., 150.), PHOTO, VIEW);
        let placement = zoom.placement(PHOTO, VIEW);
        assert!(close(placement.x, 200. - 1000.));
        assert!(close(placement.y, 150. - 750.));
    }

    #[test]
    fn zooming_at_a_corner_leaves_no_gap() {
        let zoom = Zoom::Fit.zoom_to(1., (0., 0.), PHOTO, VIEW);
        let placement = zoom.placement(PHOTO, VIEW);
        assert!(close(placement.x, 0.) && close(placement.y, 0.));
    }

    #[test]
    fn the_wheel_zooms_in_when_scrolling_up_and_out_when_down() {
        let zoomed = Zoom::Fit.wheel(100., (400., 300.), PHOTO, VIEW);
        assert!(zoomed.scale(PHOTO, VIEW) > 0.5);
        let back = zoomed.wheel(-1000., (400., 300.), PHOTO, VIEW);
        assert_eq!(back, Zoom::Fit);
    }

    #[test]
    fn panning_stops_at_the_photo_edges() {
        let zoom = Zoom::Fit.actual_size(PHOTO, VIEW);
        let far = zoom.pan(-100_000., -100_000., PHOTO, VIEW);
        let placement = far.placement(PHOTO, VIEW);
        assert!(close(placement.x, 800. - 4000.) && close(placement.y, 600. - 3000.));
        let back = far.pan(100_000., 100_000., PHOTO, VIEW);
        let placement = back.placement(PHOTO, VIEW);
        assert!(close(placement.x, 0.) && close(placement.y, 0.));
        assert_eq!(Zoom::Fit.pan(50., 50., PHOTO, VIEW), Zoom::Fit);
    }

    #[test]
    fn a_narrow_photo_stays_centred_across_while_it_pans_down() {
        let tall = Extent::new(500., 3000.);
        let zoom = Zoom::Fit.actual_size(tall, VIEW).pan(0., -400., tall, VIEW);
        let placement = zoom.placement(tall, VIEW);
        assert!(close(placement.x, 150.));
        assert!(placement.y < 0.);
    }

    #[test]
    fn an_unmeasured_viewport_changes_nothing() {
        let empty = Extent::new(0., 0.);
        assert_eq!(Zoom::Fit.step_in(PHOTO, empty), Zoom::Fit);
    }
}
