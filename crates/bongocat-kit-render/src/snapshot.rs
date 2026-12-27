//! Turning a validated kit and pressed inputs into an immutable draw list.
//!
//! A [`PreparedPicture`] decodes the kit's pose pictures and any custom
//! keyboard or mouse picture once. [`PreparedPicture::snapshot`] resolves the
//! pose from the pressed set and builds the layers back to front: the input
//! base (custom picture, or board and key caps), the pose picture over it,
//! then the product's own zone tints, pressed glow and key labels on top. This
//! is the PLAN §7 order: keyboard and mouse, pose, glow and labels. Every layer
//! is in rendered bitmap pixels, so the rasterizer needs no knowledge of kits.

use std::collections::BTreeSet;
use std::sync::Arc;

use bongocat_kit::{
    InputStyle, KeyCode, KeyMapping, KeyShape, KeyboardSize, Kit, KitInput, MouseZone,
    NormalizedRect, Pose, Rgba, mouse_template, mouse_zone_for_button,
};

use crate::image::PictureImage;
use crate::{MAXIMUM_RENDER_WIDTH, PictureRenderError};

/// Opacity of the product's key zone tint over a creator's own input picture.
const ZONE_TINT_OPACITY: f32 = 0.32;

/// A rectangle in rendered bitmap pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl PixelRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// Shrink the rectangle by `amount` on every side, never past its center.
    pub fn inset(self, amount: f32) -> Self {
        let amount = amount.max(0.0).min(self.width / 2.0).min(self.height / 2.0);
        Self::new(
            self.x + amount,
            self.y + amount,
            (self.width - amount * 2.0).max(0.0),
            (self.height - amount * 2.0).max(0.0),
        )
    }

    /// Grow the rectangle by `amount` on every side.
    pub fn expand(self, amount: f32) -> Self {
        let amount = amount.max(0.0);
        Self::new(
            self.x - amount,
            self.y - amount,
            self.width + amount * 2.0,
            self.height + amount * 2.0,
        )
    }
}

/// One layer of a picture frame, back to front.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureLayer {
    /// A decoded kit picture stretched to `rect`, at `opacity` in `0.0..=1.0`.
    Image {
        image: Arc<PictureImage>,
        rect: PixelRect,
        opacity: f32,
    },
    /// A filled rounded rectangle: input board, key cap, zone tint or glow.
    RoundedRect {
        rect: PixelRect,
        radius: f32,
        color: Rgba,
    },
    /// One key label, centered and fitted inside `rect`.
    Label {
        text: &'static str,
        rect: PixelRect,
        color: Rgba,
    },
}

/// One complete picture frame: the canvas size, resolved pose and layer list.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureSnapshot {
    pub width: u32,
    pub height: u32,
    pub pose: Pose,
    pub layers: Vec<PictureLayer>,
}

struct PreparedKeyboard {
    rect: NormalizedRect,
    zones: Vec<PreparedZone>,
    picture: Option<Arc<PictureImage>>,
}

struct PreparedZone {
    key: KeyCode,
    label: &'static str,
    rect: NormalizedRect,
}

struct PreparedMouse {
    rect: NormalizedRect,
    zones: [bongocat_kit::MouseZoneRect; 5],
    picture: Option<Arc<PictureImage>>,
}

/// A validated kit decoded and laid out for drawing.
pub struct PreparedPicture {
    width: u32,
    height: u32,
    canvas: (u32, u32),
    pose_images: [Arc<PictureImage>; 4],
    keyboard: Option<PreparedKeyboard>,
    mouse: Option<PreparedMouse>,
    mapping: KeyMapping,
    keyboard_size: KeyboardSize,
    style: InputStyle,
    show_key_labels: bool,
}

/// The rendered size for a kit canvas: keep the aspect, cap the width.
pub fn render_size(canvas: (u32, u32)) -> (u32, u32) {
    let (canvas_width, canvas_height) = canvas;
    let canvas_width = canvas_width.max(1);
    let canvas_height = canvas_height.max(1);
    if canvas_width <= MAXIMUM_RENDER_WIDTH {
        return (canvas_width, canvas_height);
    }
    let width = MAXIMUM_RENDER_WIDTH;
    let height = (u64::from(canvas_height) * u64::from(width) + u64::from(canvas_width) / 2)
        / u64::from(canvas_width);
    (width, height.max(1) as u32)
}

fn load_kit_image(kit: &Kit, reference: &str) -> Result<Arc<PictureImage>, PictureRenderError> {
    let bytes = kit
        .file(reference)
        .ok_or_else(|| PictureRenderError::new(format!("kit does not store {reference}")))?;
    Ok(Arc::new(PictureImage::from_png(bytes)?))
}

fn scale_rect(rect: NormalizedRect, size_percent: u16) -> NormalizedRect {
    let scale = f32::from(size_percent) / 100.0;
    let width = rect.width * scale;
    let height = rect.height * scale;
    NormalizedRect::new(
        rect.center_x() - width / 2.0,
        rect.center_y() - height / 2.0,
        width,
        height,
    )
}

fn color_alpha(alpha: u8, factor: f32) -> u8 {
    (f32::from(alpha) * factor.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8
}

fn with_alpha(color: Rgba, alpha: u8) -> Rgba {
    Rgba::with_alpha(color.r, color.g, color.b, alpha)
}

impl PreparedPicture {
    /// Decode a validated kit and lay its parts out once.
    pub fn new(kit: &Kit) -> Result<Self, PictureRenderError> {
        let canvas = kit.canvas_size();
        let (width, height) = render_size(canvas);
        let poses = &kit.manifest().poses;
        let mut pose_images = Vec::with_capacity(4);
        for pose in [Pose::Idle, Pose::LeftPaw, Pose::RightPaw, Pose::BothPaws] {
            let reference = pose.reference(poses).ok_or_else(|| {
                PictureRenderError::new(format!("kit has no {} pose picture", pose.name()))
            })?;
            pose_images.push(load_kit_image(kit, reference)?.downscaled_to(width, height));
        }
        let pose_images: [Arc<PictureImage>; 4] = pose_images
            .try_into()
            .expect("four required poses were just collected");
        let manifest = kit.manifest();
        let style = manifest.input.style.clone();
        let keyboard = if manifest.input.keyboard.visible {
            let rect = scale_rect(kit.keyboard_rect(), style.size_percent);
            let board =
                normalized_pixels(rect, PixelRect::new(0.0, 0.0, width as f32, height as f32));
            let picture = manifest
                .input
                .keyboard
                .custom_picture
                .as_deref()
                .map(|reference| {
                    load_kit_image(kit, reference).map(|image| {
                        image.downscaled_to(pixel_extent(board.width), pixel_extent(board.height))
                    })
                })
                .transpose()?;
            Some(PreparedKeyboard {
                rect,
                zones: kit
                    .keyboard_geometry()
                    .zones()
                    .iter()
                    .map(|zone| PreparedZone {
                        key: zone.key,
                        label: zone.label,
                        rect: zone.rect,
                    })
                    .collect(),
                picture,
            })
        } else {
            None
        };
        let mouse = if manifest.input.mouse.visible {
            let rect = scale_rect(kit.mouse_rect(), style.size_percent);
            let board =
                normalized_pixels(rect, PixelRect::new(0.0, 0.0, width as f32, height as f32));
            let picture = manifest
                .input
                .mouse
                .custom_picture
                .as_deref()
                .map(|reference| {
                    load_kit_image(kit, reference).map(|image| {
                        image.downscaled_to(pixel_extent(board.width), pixel_extent(board.height))
                    })
                })
                .transpose()?;
            Some(PreparedMouse {
                rect,
                zones: mouse_template(),
                picture,
            })
        } else {
            None
        };
        Ok(Self {
            width,
            height,
            canvas,
            pose_images,
            keyboard,
            mouse,
            mapping: manifest.input.mapping.clone(),
            keyboard_size: manifest.input.keyboard.size,
            style,
            show_key_labels: manifest.input.show_key_labels,
        })
    }

    /// The kit canvas size these pictures were prepared from.
    pub fn canvas_size(&self) -> (u32, u32) {
        self.canvas
    }

    /// The rendered bitmap size.
    pub fn render_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Build the draw list for `pressed`.
    pub fn snapshot(&self, pressed: &BTreeSet<KitInput>) -> PictureSnapshot {
        let pose = self.mapping.resolve_pose(self.keyboard_size, pressed);
        let width = self.width as f32;
        let height = self.height as f32;
        let to_pixels = |rect: NormalizedRect| {
            PixelRect::new(
                rect.x * width,
                rect.y * height,
                rect.width * width,
                rect.height * height,
            )
        };
        let opacity = f32::from(self.style.opacity_percent) / 100.0;
        let mut layers = Vec::new();

        // Input base: a creator's own picture, or the product's board and caps.
        if let Some(keyboard) = &self.keyboard {
            let board = to_pixels(keyboard.rect);
            if let Some(picture) = &keyboard.picture {
                layers.push(PictureLayer::Image {
                    image: Arc::clone(picture),
                    rect: board,
                    opacity,
                });
            } else {
                self.push_board(&mut layers, board, opacity);
                for zone in &keyboard.zones {
                    let cell = key_cell(zone.rect, board);
                    let inner = key_inner(cell, self.style.key_gap_percent);
                    let color = with_alpha(
                        self.style.key_color,
                        color_alpha(self.style.key_color.a, opacity),
                    );
                    if color.a > 0 && inner.width > 0.0 && inner.height > 0.0 {
                        layers.push(PictureLayer::RoundedRect {
                            rect: inner,
                            radius: self.key_radius(inner),
                            color,
                        });
                    }
                }
            }
        }
        if let Some(mouse) = &self.mouse {
            let board = to_pixels(mouse.rect);
            if let Some(picture) = &mouse.picture {
                layers.push(PictureLayer::Image {
                    image: Arc::clone(picture),
                    rect: board,
                    opacity,
                });
            } else {
                self.push_board(&mut layers, board, opacity);
                for zone in &mouse.zones {
                    let cell = normalized_pixels(zone.rect, board);
                    let inner = key_inner(cell, self.style.key_gap_percent);
                    let color = with_alpha(
                        self.style.mouse_color,
                        color_alpha(self.style.mouse_color.a, opacity),
                    );
                    if color.a > 0 && inner.width > 0.0 && inner.height > 0.0 {
                        layers.push(PictureLayer::RoundedRect {
                            rect: inner,
                            radius: self.mouse_radius(inner),
                            color,
                        });
                    }
                }
            }
        }

        // The pose picture, in front of the input base and behind the feedback.
        layers.push(PictureLayer::Image {
            image: Arc::clone(&self.pose_images[pose_index(pose)]),
            rect: PixelRect::new(0.0, 0.0, width, height),
            opacity: 1.0,
        });

        // Zone tints over a creator's own input pictures.
        if let Some(keyboard) = &self.keyboard
            && keyboard.picture.is_some()
        {
            let board = to_pixels(keyboard.rect);
            let color = with_alpha(
                self.style.key_color,
                color_alpha(self.style.key_color.a, opacity * ZONE_TINT_OPACITY),
            );
            if color.a > 0 {
                for zone in &keyboard.zones {
                    let inner = key_inner(key_cell(zone.rect, board), self.style.key_gap_percent);
                    layers.push(PictureLayer::RoundedRect {
                        rect: inner,
                        radius: self.key_radius(inner),
                        color,
                    });
                }
            }
        }
        if let Some(mouse) = &self.mouse
            && mouse.picture.is_some()
        {
            let board = to_pixels(mouse.rect);
            let color = with_alpha(
                self.style.mouse_color,
                color_alpha(self.style.mouse_color.a, opacity * ZONE_TINT_OPACITY),
            );
            if color.a > 0 {
                for zone in &mouse.zones {
                    let inner = key_inner(
                        normalized_pixels(zone.rect, board),
                        self.style.key_gap_percent,
                    );
                    layers.push(PictureLayer::RoundedRect {
                        rect: inner,
                        radius: self.mouse_radius(inner),
                        color,
                    });
                }
            }
        }

        // Pressed glow: keys and mouse zones under a held control.
        let glow_strength = f32::from(self.style.glow_strength) / 100.0;
        let glow_color = with_alpha(
            self.style.glow_color,
            color_alpha(self.style.glow_color.a, opacity * glow_strength),
        );
        if glow_color.a > 0 {
            if let Some(keyboard) = &self.keyboard {
                let board = to_pixels(keyboard.rect);
                for zone in &keyboard.zones {
                    if !pressed.contains(&KitInput::Key(zone.key)) {
                        continue;
                    }
                    let inner = key_inner(key_cell(zone.rect, board), self.style.key_gap_percent);
                    let spread = inner.width.min(inner.height) * 0.5 * glow_strength;
                    layers.push(PictureLayer::RoundedRect {
                        rect: inner.expand(spread),
                        radius: self.key_radius(inner) + spread,
                        color: glow_color,
                    });
                }
            }
            if let Some(mouse) = &self.mouse {
                let board = to_pixels(mouse.rect);
                let lit = lit_mouse_zones(pressed);
                for zone in &mouse.zones {
                    if !lit.contains(&zone.zone) {
                        continue;
                    }
                    let inner = key_inner(
                        normalized_pixels(zone.rect, board),
                        self.style.key_gap_percent,
                    );
                    let spread = inner.width.min(inner.height) * 0.5 * glow_strength;
                    layers.push(PictureLayer::RoundedRect {
                        rect: inner.expand(spread),
                        radius: self.mouse_radius(inner) + spread,
                        color: glow_color,
                    });
                }
            }
        }

        // Key labels are the topmost product layer.
        if self.show_key_labels
            && let Some(keyboard) = &self.keyboard
        {
            let color = with_alpha(
                self.style.label_color,
                color_alpha(self.style.label_color.a, opacity),
            );
            if color.a > 0 {
                let board = to_pixels(keyboard.rect);
                for zone in &keyboard.zones {
                    let inner = key_inner(key_cell(zone.rect, board), self.style.key_gap_percent);
                    layers.push(PictureLayer::Label {
                        text: zone.label,
                        rect: inner,
                        color,
                    });
                }
            }
        }

        PictureSnapshot {
            width: self.width,
            height: self.height,
            pose,
            layers,
        }
    }

    fn push_board(&self, layers: &mut Vec<PictureLayer>, board: PixelRect, opacity: f32) {
        let color = with_alpha(
            self.style.background_color,
            color_alpha(self.style.background_color.a, opacity),
        );
        if color.a == 0 {
            return;
        }
        let radius = self.board_radius(board);
        layers.push(PictureLayer::RoundedRect {
            rect: board,
            radius,
            color,
        });
    }

    fn board_radius(&self, rect: PixelRect) -> f32 {
        rect.width.min(rect.height) * f32::from(self.style.corner_roundness_percent) / 200.0
    }

    fn key_radius(&self, rect: PixelRect) -> f32 {
        let minimum = rect.width.min(rect.height);
        match self.style.key_shape {
            KeyShape::Square => 0.0,
            KeyShape::Rounded => minimum * f32::from(self.style.corner_roundness_percent) / 100.0,
            KeyShape::Pill => minimum / 2.0,
        }
    }

    fn mouse_radius(&self, rect: PixelRect) -> f32 {
        rect.width.min(rect.height) * f32::from(self.style.corner_roundness_percent) / 200.0
    }
}

const fn pose_index(pose: Pose) -> usize {
    match pose {
        Pose::Idle => 0,
        Pose::LeftPaw => 1,
        Pose::RightPaw => 2,
        Pose::BothPaws => 3,
    }
}

fn pixel_extent(value: f32) -> u32 {
    value.max(1.0).ceil() as u32
}

fn normalized_pixels(rect: NormalizedRect, area: PixelRect) -> PixelRect {
    PixelRect::new(
        area.x + rect.x * area.width,
        area.y + rect.y * area.height,
        rect.width * area.width,
        rect.height * area.height,
    )
}

fn key_cell(rect: NormalizedRect, board: PixelRect) -> PixelRect {
    normalized_pixels(rect, board)
}

fn key_inner(cell: PixelRect, gap_percent: u8) -> PixelRect {
    let gap = cell.width.min(cell.height) * f32::from(gap_percent) / 100.0;
    cell.inset(gap / 2.0)
}

fn lit_mouse_zones(pressed: &BTreeSet<KitInput>) -> Vec<MouseZone> {
    let mut lit = Vec::new();
    for input in pressed {
        let zone = match input {
            KitInput::Mouse(button) => mouse_zone_for_button(*button),
            KitInput::Wheel(_) => Some(MouseZone::Wheel),
            KitInput::Key(_) | KitInput::Gamepad(_) => None,
        };
        if let Some(zone) = zone
            && !lit.contains(&zone)
        {
            lit.push(zone);
        }
    }
    lit
}
