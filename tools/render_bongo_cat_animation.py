"""Render the real BongoCat model frames for the download website.

This is an offline developer tool, not part of the app. It drives the bundled
Live2D model through the vendored Cubism Core DLL with the same parameters,
breath, eye blink and pressed-key overlays the app uses, rasterizes the model's
drawables on the CPU and writes:

- `assets/bongo-cat-demo.webp`: the hero loop (612x414, 8 s). A Pillow-drawn
  browser bar sits above the cat; after the fixed `github.com/` prefix the cat
  types `khanghbduong02` key by key, the cursor and the cat's mouse paw move back
  and forth, then it clicks "Open GitHub".
- `assets/bongo-cat-demo-idle.png`: one frame of the hero loop for
  reduced-motion visitors.
- `assets/bongo-cat.webp`: the same 8 s timeline with the cat only (612x354,
  transparent background), used by the OBS illustration.
- `assets/bongo-cat-idle.png`: one resting frame of the cat-only loop.

Requirements: Python 3 with `numpy` and `Pillow`, the Windows Cubism Core DLL
from `vendor/cubism`, and the fonts used for the browser bar (Consolas and
Segoe UI on Windows, with a Pillow fallback). Run from the repository root:

    python tools/render_bongo_cat_animation.py

The default output directory is `website/assets`. The rasterizer follows the
app's Windows renderer: premultiplied alpha, straight-up bilinear sampling, one
canvas-sized mask buffer per masked drawable (mask drawables drawn at opacity
1), normal blend and the model's render order; the background and each pressed
key image are full-canvas quads under and over the model. The browser bar and
cursor are drawn with Pillow in the same frame space.
"""

import argparse
import ctypes
import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

DEFAULT_MODEL_DIR = Path("resources/models/standard")
DEFAULT_DLL = Path(
    "vendor/cubism/5-r.5/Core/dll/windows/x86_64/Live2DCubismCore.dll"
)

# Clip timing: both loops share one 8 s timeline so the hero browser bar and the
# cat-only loop stay in step. Breath periods divide the loop length and blinks
# land at 1.2 s, 3.2 s, 5.2 s and 7.2 s (the app's 180 ms closed time).
LOOP_SECONDS = 8.0
FRAME_RATE = 20
BLINK_PERIOD = 2.0
BLINK_CLOSED = 0.18
BLINK_OFFSET = 0.8
POSTER_TIME = 7.05

# Reference breath from the app, with periods scaled to divide the loop.
BREATH = [
    ("ParamAngleX", 15.0, 4.0),
    ("ParamAngleY", 8.0, 2.0),
    ("ParamAngleZ", 10.0, 4.0),
    ("ParamBodyAngleX", 4.0, 8.0),
    ("ParamBreath", 0.5, 2.0),
]
BREATH_WEIGHT = 0.5

# Typing: the cat enters the account name after the fixed URL prefix.
ACCOUNT = "khanghbduong02"
GITHUB_PREFIX = "github.com/"
TYPING_START = 0.40
CHAR_STEP = 0.24
KEY_HOLD = 0.15
PAW_RAMP = 0.09


def key_for_char(char):
    if char.isdigit():
        return f"Num{char}"
    return f"Key{char.upper()}"


TYPING_KEYS = [key_for_char(char) for char in ACCOUNT]

# Demo frame geometry (the 612x354 cat render sits under the 60 px browser bar).
CAT_WIDTH = 612
CAT_HEIGHT = 354
BAR_HEIGHT = 60
DEMO_WIDTH = 612
DEMO_HEIGHT = BAR_HEIGHT + CAT_HEIGHT
# The overlay contents and cursor reach only a little below the bar.
OVERLAY_HEIGHT = BAR_HEIGHT + 36
URL_FIELD = (80.0, 13.0, 444.0, 45.0)
OPEN_BUTTON = (456.0, 13.0, 596.0, 45.0)
BUTTON_CENTER = (
    (OPEN_BUTTON[0] + OPEN_BUTTON[2]) / 2.0,
    (OPEN_BUTTON[1] + OPEN_BUTTON[3]) / 2.0,
)

# Mouse timeline and cursor keys: the cursor sweeps back and forth over the
# address field, moves onto "Open GitHub", clicks, then settles below the button
# while the label changes to "Opened". Each key is (time, tip x, tip y) in demo
# frame pixels.
CURSOR_APPEAR = 3.80
CURSOR_HOVER = 5.68
CLICK_PRESS = 6.00
CLICK_RELEASE = 6.24
CURSOR_SETTLE = 6.50
CURSOR_FADE_START = 6.95
CURSOR_GONE = 7.35
RIPPLE_TIME = 0.45
UI_FADE_IN = 0.18
UI_FADE_OUT_START = 7.35
UI_FADE_OUT_END = 7.85

MOUSE_POINTER_KEYS = (
    (CURSOR_APPEAR, 430.0, 32.0),
    (4.28, 240.0, 28.0),
    (4.80, 430.0, 32.0),
    (5.22, 320.0, 28.0),
    (CURSOR_HOVER, BUTTON_CENTER[0], BUTTON_CENTER[1]),
    (CLICK_PRESS, BUTTON_CENTER[0], BUTTON_CENTER[1] + 0.5),
    (CLICK_RELEASE, BUTTON_CENTER[0], BUTTON_CENTER[1] + 1.0),
    (CURSOR_SETTLE, BUTTON_CENTER[0] + 28.0, BUTTON_CENTER[1] + 20.0),
)


# --- Cubism model rasterizer -------------------------------------------------


class Vec2(ctypes.Structure):
    _fields_ = [("x", ctypes.c_float), ("y", ctypes.c_float)]


def align_up(value, alignment):
    return (value + alignment - 1) // alignment * alignment


def aligned_buffer(size, alignment):
    raw = ctypes.create_string_buffer(size + alignment)
    address = ctypes.addressof(raw)
    offset = align_up(address, alignment) - address
    return raw, address + offset


def load_core(path):
    core = ctypes.CDLL(str(path))
    pointer = ctypes.POINTER
    core.csmReviveMocInPlace.restype = ctypes.c_void_p
    core.csmReviveMocInPlace.argtypes = [ctypes.c_void_p, ctypes.c_uint]
    core.csmGetSizeofModel.restype = ctypes.c_uint
    core.csmGetSizeofModel.argtypes = [ctypes.c_void_p]
    core.csmInitializeModelInPlace.restype = ctypes.c_void_p
    core.csmInitializeModelInPlace.argtypes = [
        ctypes.c_void_p,
        ctypes.c_void_p,
        ctypes.c_uint,
    ]
    core.csmUpdateModel.restype = None
    core.csmUpdateModel.argtypes = [ctypes.c_void_p]
    core.csmReadCanvasInfo.restype = None
    core.csmReadCanvasInfo.argtypes = [
        ctypes.c_void_p,
        pointer(Vec2),
        pointer(Vec2),
        pointer(ctypes.c_float),
    ]
    for name, restype in [
        ("csmGetParameterCount", ctypes.c_int),
        ("csmGetParameterIds", pointer(ctypes.c_char_p)),
        ("csmGetParameterValues", pointer(ctypes.c_float)),
        ("csmGetParameterMinimumValues", pointer(ctypes.c_float)),
        ("csmGetParameterMaximumValues", pointer(ctypes.c_float)),
        ("csmGetParameterDefaultValues", pointer(ctypes.c_float)),
        ("csmGetDrawableCount", ctypes.c_int),
        ("csmGetDrawableIds", pointer(ctypes.c_char_p)),
        ("csmGetDrawableTextureIndices", pointer(ctypes.c_int)),
        ("csmGetRenderOrders", pointer(ctypes.c_int)),
        ("csmGetDrawableOpacities", pointer(ctypes.c_float)),
        ("csmGetDrawableMaskCounts", pointer(ctypes.c_int)),
        ("csmGetDrawableMasks", pointer(pointer(ctypes.c_int))),
        ("csmGetDrawableVertexCounts", pointer(ctypes.c_int)),
        ("csmGetDrawableVertexPositions", pointer(pointer(Vec2))),
        ("csmGetDrawableVertexUvs", pointer(pointer(Vec2))),
        ("csmGetDrawableIndexCounts", pointer(ctypes.c_int)),
        ("csmGetDrawableIndices", pointer(pointer(ctypes.c_ushort))),
        ("csmGetDrawableConstantFlags", pointer(ctypes.c_ubyte)),
    ]:
        function = getattr(core, name)
        function.restype = restype
        function.argtypes = [ctypes.c_void_p]
    return core


def load_premultiplied(path):
    image = Image.open(path).convert("RGBA")
    data = np.asarray(image, dtype=np.float32) / 255.0
    data[..., :3] *= data[..., 3:4]
    return data


def sample_bilinear(tex, tx, ty):
    height, width = tex.shape[:2]
    tx = np.clip(tx, 0.0, width - 1.0)
    ty = np.clip(ty, 0.0, height - 1.0)
    x0 = np.floor(tx).astype(np.int32)
    y0 = np.floor(ty).astype(np.int32)
    x1 = np.minimum(x0 + 1, width - 1)
    y1 = np.minimum(y0 + 1, height - 1)
    fx = (tx - x0)[:, None]
    fy = (ty - y0)[:, None]
    top = tex[y0, x0] * (1.0 - fx) + tex[y0, x1] * fx
    bottom = tex[y1, x0] * (1.0 - fx) + tex[y1, x1] * fx
    return top * (1.0 - fy) + bottom * fy


def triangles(positions, uv_px, indices, width, height):
    """Yield (ya, yb, xa, xb, iy, ix, tx, ty) for each covered triangle area."""
    for base in range(0, len(indices), 3):
        i0, i1, i2 = indices[base], indices[base + 1], indices[base + 2]
        x0p, y0p = positions[i0]
        x1p, y1p = positions[i1]
        x2p, y2p = positions[i2]
        den = (x1p - x0p) * (y2p - y0p) - (y1p - y0p) * (x2p - x0p)
        if abs(den) < 1e-9:
            continue
        xa = max(0, int(math.floor(min(x0p, x1p, x2p))))
        xb = min(width, int(math.ceil(max(x0p, x1p, x2p))) + 1)
        ya = max(0, int(math.floor(min(y0p, y1p, y2p))))
        yb = min(height, int(math.ceil(max(y0p, y1p, y2p))) + 1)
        if xa >= xb or ya >= yb:
            continue
        xs = np.arange(xa, xb, dtype=np.float32) + 0.5
        ys = np.arange(ya, yb, dtype=np.float32) + 0.5
        gx, gy = np.meshgrid(xs, ys)
        v2x = gx - x0p
        v2y = gy - y0p
        v1x = x2p - x0p
        v1y = y2p - y0p
        v0x = x1p - x0p
        v0y = y1p - y0p
        b2 = (v0x * v2y - v0y * v2x) / den
        b1 = (v2x * v1y - v2y * v1x) / den
        b0 = 1.0 - b1 - b2
        inside = (b0 >= 0.0) & (b1 >= 0.0) & (b2 >= 0.0)
        iy, ix = np.nonzero(inside)
        if iy.size == 0:
            continue
        w0 = b0[iy, ix]
        w1 = b1[iy, ix]
        w2 = b2[iy, ix]
        tx = w0 * uv_px[i0, 0] + w1 * uv_px[i1, 0] + w2 * uv_px[i2, 0]
        ty = w0 * uv_px[i0, 1] + w1 * uv_px[i1, 1] + w2 * uv_px[i2, 1]
        yield ya, yb, xa, xb, iy, ix, tx, ty


def draw_mesh_color(canvas, positions, uv_px, indices, tex, opacity, mask, inverted):
    height, width = canvas.shape[:2]
    for ya, yb, xa, xb, iy, ix, tx, ty in triangles(
        positions, uv_px, indices, width, height
    ):
        src = sample_bilinear(tex, tx, ty)
        coverage = np.full(iy.size, opacity, dtype=np.float32)
        if mask is not None:
            mask_values = mask[ya + iy, xa + ix]
            if inverted:
                mask_values = 1.0 - mask_values
            coverage *= mask_values
        src = src * coverage[:, None]
        dst = canvas[ya:yb, xa:xb]
        dst[iy, ix] = src + dst[iy, ix] * (1.0 - src[:, 3:4])


def draw_mesh_mask(target, positions, uv_px, indices, tex):
    height, width = target.shape[:2]
    for ya, yb, xa, xb, iy, ix, tx, ty in triangles(
        positions, uv_px, indices, width, height
    ):
        alpha = sample_bilinear(tex, tx, ty)[:, 3]
        dst = target[ya:yb, xa:xb]
        dst[iy, ix] = alpha + dst[iy, ix] * (1.0 - alpha)


class Model:
    def __init__(self, core, model_dir, scale):
        self.core = core
        self.scale = scale
        moc_bytes = (model_dir / "demomodel.moc3").read_bytes()
        self.moc_raw, moc_address = aligned_buffer(len(moc_bytes), 64)
        ctypes.memmove(moc_address, moc_bytes, len(moc_bytes))
        moc = core.csmReviveMocInPlace(moc_address, len(moc_bytes))
        if not moc:
            raise RuntimeError("the model moc could not be revived")
        model_size = core.csmGetSizeofModel(moc)
        self.model_raw, model_address = aligned_buffer(model_size, 16)
        self.model = core.csmInitializeModelInPlace(moc, model_address, model_size)
        if not self.model:
            raise RuntimeError("the model could not be initialized")
        size, origin = Vec2(), Vec2()
        pixels_per_unit = ctypes.c_float()
        core.csmReadCanvasInfo(
            self.model,
            ctypes.byref(size),
            ctypes.byref(origin),
            ctypes.byref(pixels_per_unit),
        )
        self.canvas_width = int(round(size.x))
        self.canvas_height = int(round(size.y))
        self.origin = (origin.x, origin.y)
        self.pixels_per_unit = pixels_per_unit.value
        self.width = self.canvas_width * scale
        self.height = self.canvas_height * scale

        parameter_ids = core.csmGetParameterIds(self.model)
        minimum = core.csmGetParameterMinimumValues(self.model)
        maximum = core.csmGetParameterMaximumValues(self.model)
        default = core.csmGetParameterDefaultValues(self.model)
        self.param_values = core.csmGetParameterValues(self.model)
        self.params = {}
        for index in range(core.csmGetParameterCount(self.model)):
            self.params[parameter_ids[index].decode()] = (
                index,
                minimum[index],
                maximum[index],
                default[index],
            )

        texture_indices = core.csmGetDrawableTextureIndices(self.model)
        drawable_count = core.csmGetDrawableCount(self.model)
        self.textures = [
            load_premultiplied(
                model_dir / "demomodel.1024" / f"texture_{index:02d}.png"
            )
            for index in range(
                max(texture_indices[d] for d in range(drawable_count)) + 1
            )
        ]
        drawable_ids = core.csmGetDrawableIds(self.model)
        orders = core.csmGetRenderOrders(self.model)
        vertex_counts = core.csmGetDrawableVertexCounts(self.model)
        vertex_positions = core.csmGetDrawableVertexPositions(self.model)
        vertex_uvs = core.csmGetDrawableVertexUvs(self.model)
        index_counts = core.csmGetDrawableIndexCounts(self.model)
        index_lists = core.csmGetDrawableIndices(self.model)
        mask_counts = core.csmGetDrawableMaskCounts(self.model)
        mask_lists = core.csmGetDrawableMasks(self.model)
        flags = core.csmGetDrawableConstantFlags(self.model)
        self.drawables = []
        for d in range(drawable_count):
            texture = self.textures[texture_indices[d]]
            uv_px = np.zeros((vertex_counts[d], 2), dtype=np.float32)
            for v in range(vertex_counts[d]):
                # Cubism's v = 0 is the bottom of the texture; PIL rows start at
                # the top.
                uv_px[v, 0] = vertex_uvs[d][v].x * texture.shape[1]
                uv_px[v, 1] = (1.0 - vertex_uvs[d][v].y) * texture.shape[0]
            self.drawables.append(
                {
                    "name": drawable_ids[d].decode(),
                    "texture": texture,
                    "order": orders[d],
                    "uv": uv_px,
                    "indices": np.array(
                        [index_lists[d][i] for i in range(index_counts[d])],
                        dtype=np.int32,
                    ),
                    "masks": [mask_lists[d][m] for m in range(mask_counts[d])],
                    "inverted": bool(flags[d] & 8),
                }
            )
        self.order = sorted(range(drawable_count), key=lambda d: (orders[d], d))

    def positions(self, drawable):
        raw = self.core.csmGetDrawableVertexPositions(self.model)
        count = len(self.drawables[drawable]["uv"])
        points = np.zeros((count, 2), dtype=np.float32)
        origin_x, origin_y = self.origin
        for v in range(count):
            points[v, 0] = (
                raw[drawable][v].x * self.pixels_per_unit + origin_x
            ) * self.scale
            points[v, 1] = (
                origin_y - raw[drawable][v].y * self.pixels_per_unit
            ) * self.scale
        return points

    def set_normalized(self, name, normalized):
        if name not in self.params:
            return
        index, low, high, default = self.params[name]
        normalized = max(-1.0, min(1.0, normalized))
        if normalized >= 0.0:
            self.param_values[index] = default + (high - default) * normalized
        else:
            self.param_values[index] = default + (default - low) * normalized

    def add(self, name, amount):
        if name not in self.params:
            return
        index, low, high, _default = self.params[name]
        self.param_values[index] = max(low, min(high, self.param_values[index] + amount))

    def reset_defaults(self):
        for index, _low, _high, default in self.params.values():
            self.param_values[index] = default

    def update(self):
        self.core.csmUpdateModel(self.model)

    def apply(self, moment):
        left, right, mouse_left, right_click, pointer_x, _keys, t = moment
        self.reset_defaults()
        self.set_normalized("CatParamLeftHandDown", left)
        self.set_normalized("CatParamRightHandDown", right)
        self.set_normalized("ParamMouseLeftDown", mouse_left)
        self.set_normalized("ParamMouseRightDown", right_click)
        self.set_normalized("ParamMouseX", pointer_x)
        for name, peak, period in BREATH:
            if name == "ParamBreath":
                target = 0.5 + 0.5 * math.sin(2.0 * math.pi * t / period)
            else:
                target = peak * math.sin(2.0 * math.pi * t / period)
            self.add(name, target * BREATH_WEIGHT)
        # Follow the cursor with a small head turn, as the app's pointer tracking
        # does. The standard model's eyeball parameters have no visible effect.
        self.add("ParamAngleX", pointer_x * 6.0)
        closed = ((t + BLINK_OFFSET) % BLINK_PERIOD) < BLINK_CLOSED
        self.set_normalized("ParamEyeLOpen", -1.0 if closed else 0.0)
        self.set_normalized("ParamEyeROpen", -1.0 if closed else 0.0)
        self.update()

    def render(self, moment, background, key_images):
        canvas = np.zeros((self.height, self.width, 4), dtype=np.float32)
        quad_uv = np.array(
            [
                [0.0, 0.0],
                [background.shape[1], 0.0],
                [background.shape[1], background.shape[0]],
                [0.0, background.shape[0]],
            ],
            dtype=np.float32,
        )
        quad_positions = np.array(
            [
                [0.0, 0.0],
                [self.width, 0.0],
                [self.width, self.height],
                [0.0, self.height],
            ],
            dtype=np.float32,
        )
        quad_indices = [0, 1, 2, 0, 2, 3]
        draw_mesh_color(
            canvas, quad_positions, quad_uv, quad_indices, background, 1.0, None, False
        )
        opacities = self.core.csmGetDrawableOpacities(self.model)
        masks = {}
        for d in self.order:
            drawable = self.drawables[d]
            opacity = opacities[d]
            if opacity <= 1.0 / 255.0:
                continue
            mask = None
            if drawable["masks"]:
                if d not in masks:
                    buffer = np.zeros((self.height, self.width), dtype=np.float32)
                    for source in drawable["masks"]:
                        source_drawable = self.drawables[source]
                        draw_mesh_mask(
                            buffer,
                            self.positions(source),
                            source_drawable["uv"],
                            source_drawable["indices"],
                            source_drawable["texture"],
                        )
                    masks[d] = buffer
                mask = masks[d]
            draw_mesh_color(
                canvas,
                self.positions(d),
                drawable["uv"],
                drawable["indices"],
                drawable["texture"],
                opacity,
                mask,
                drawable["inverted"],
            )
        for name in moment[5]:
            image = key_images[name]
            uv = np.array(
                [
                    [0.0, 0.0],
                    [image.shape[1], 0.0],
                    [image.shape[1], image.shape[0]],
                    [0.0, image.shape[0]],
                ],
                dtype=np.float32,
            )
            draw_mesh_color(
                canvas, quad_positions, uv, quad_indices, image, 1.0, None, False
            )
        return canvas


# --- Timeline and model parameters ------------------------------------------


def pulse(t, window):
    start, end = window
    if start <= t < end:
        return min(1.0, (t - start) / PAW_RAMP)
    if end <= t < end + PAW_RAMP:
        return 1.0 - (t - end) / PAW_RAMP
    return 0.0


def clamp(value, low=0.0, high=1.0):
    return max(low, min(high, value))


def ease(value):
    value = clamp(value)
    return value * value * (3.0 - 2.0 * value)


def key_window(index):
    start = TYPING_START + index * CHAR_STEP
    return start, start + KEY_HOLD


def typing_count(t):
    if t < TYPING_START:
        return 0
    return min(len(ACCOUNT), int((t - TYPING_START) / CHAR_STEP) + 1)


def pointer_state(t):
    """Return (alpha, x, y) of the cursor tip for the demo overlay."""
    first = MOUSE_POINTER_KEYS[0]
    if t < CURSOR_APPEAR or t >= CURSOR_GONE:
        return 0.0, first[1], first[2]
    appear = ease((t - CURSOR_APPEAR) / 0.15)
    retreat = ease((CURSOR_GONE - t) / (CURSOR_GONE - CURSOR_FADE_START))
    last = MOUSE_POINTER_KEYS[-1]
    x, y = last[1], last[2]
    for (t0, x0, y0), (t1, x1, y1) in zip(MOUSE_POINTER_KEYS, MOUSE_POINTER_KEYS[1:]):
        if t < t1:
            u = ease((t - t0) / (t1 - t0))
            x = x0 + (x1 - x0) * u
            y = y0 + (y1 - y0) * u
            break
    return min(appear, retreat), x, y


def moment_at(t):
    """One moment of the loop:
    (left paw, right paw, mouse left, mouse right, pointer x, overlay keys, t).
    """
    left = 0.0
    keys = []
    for index, name in enumerate(TYPING_KEYS):
        window = key_window(index)
        left = max(left, pulse(t, window))
        if window[0] <= t < window[1]:
            keys.append(name)
    click = pulse(t, (CLICK_PRESS, CLICK_RELEASE))
    alpha, x, _y = pointer_state(t)
    pointer_x = (
        clamp((x - CAT_WIDTH / 2.0) / (CAT_WIDTH / 2.0), -1.0, 1.0) * 0.9 * alpha
    )
    return (left, click, click, 0.0, pointer_x, keys, t)


def button_state_at(t):
    if t >= CLICK_RELEASE:
        return "opened"
    if t >= CLICK_PRESS:
        return "pressed"
    if t >= CURSOR_HOVER:
        return "hover"
    return "idle"


def ui_alpha_at(t):
    appear = ease(t / UI_FADE_IN)
    vanish = ease((UI_FADE_OUT_END - t) / (UI_FADE_OUT_END - UI_FADE_OUT_START))
    return min(appear, vanish)


def caret_on(t):
    if t >= CLICK_RELEASE:
        return False
    if typing_count(t) < len(ACCOUNT):
        return True
    return (t % 0.8) < 0.45


# --- Browser-bar overlay ----------------------------------------------------

UI_SCALE = 3
MONO_FONT_PATHS = (
    "C:/Windows/Fonts/consolab.ttf",
    "C:/Windows/Fonts/consola.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
    "/System/Library/Fonts/Menlo.ttc",
)
SANS_FONT_PATHS = (
    "C:/Windows/Fonts/segoeuib.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
)
CURSOR_SHAPE = (
    (0.0, 0.0),
    (0.0, 16.2),
    (4.1, 12.5),
    (6.9, 19.4),
    (9.9, 18.1),
    (7.0, 11.4),
    (11.8, 11.4),
)
CURSOR_SCALE = 1.5


@lru_cache(maxsize=None)
def ui_font(kind, size):
    paths = MONO_FONT_PATHS if kind == "mono" else SANS_FONT_PATHS
    point_size = int(round(size * UI_SCALE))
    for path in paths:
        try:
            return ImageFont.truetype(path, point_size)
        except OSError:
            continue
    return ImageFont.load_default(size=point_size)


def scaled(value):
    return int(round(value * UI_SCALE))


def scaled_box(box):
    return tuple(scaled(value) for value in box)


def apply_alpha(layer, factor):
    if factor >= 0.999:
        return layer
    alpha = layer.getchannel("A").point(lambda value: int(value * factor + 0.5))
    faded = layer.copy()
    faded.putalpha(alpha)
    return faded


def make_bar_layer():
    """The static browser chrome above the cat, rendered at 1x."""
    width, height = DEMO_WIDTH * UI_SCALE, BAR_HEIGHT * UI_SCALE
    ramp = np.linspace(0.0, 1.0, height, dtype=np.float32)[:, None]
    top = np.array([25, 30, 44], dtype=np.float32)
    bottom = np.array([17, 21, 32], dtype=np.float32)
    rgb = top[None, :] * (1.0 - ramp) + bottom[None, :] * ramp
    pixels = np.zeros((height, width, 4), dtype=np.uint8)
    pixels[:, :, :3] = np.round(rgb)[:, None, :].astype(np.uint8)
    pixels[:, :, 3] = 255
    layer = Image.fromarray(pixels)
    draw = ImageDraw.Draw(layer)
    # Hairline separating the chrome from the transparent cat render.
    draw.rectangle((0, height - UI_SCALE, width, height), fill=(40, 47, 65, 255))
    for x, color in (
        (22, (255, 107, 107)),
        (38, (255, 200, 87)),
        (54, (90, 203, 122)),
    ):
        radius = scaled(4.5)
        cx, cy = scaled(x), scaled(30)
        draw.ellipse((cx - radius, cy - radius, cx + radius, cy + radius), fill=(*color, 255))
    return layer.resize((DEMO_WIDTH, BAR_HEIGHT), Image.Resampling.LANCZOS)


def draw_gradient_box(layer, box, radius, top, bottom):
    x0, y0, x1, y1 = scaled_box(box)
    width, height = x1 - x0, y1 - y0
    ramp = np.linspace(0.0, 1.0, height, dtype=np.float32)[:, None, None]
    top_rgb = np.array(top, dtype=np.float32)[None, None, :]
    bottom_rgb = np.array(bottom, dtype=np.float32)[None, None, :]
    rgb = np.round(top_rgb * (1.0 - ramp) + bottom_rgb * ramp).astype(np.uint8)
    pixels = np.zeros((height, width, 4), dtype=np.uint8)
    pixels[:, :, :3] = rgb
    pixels[:, :, 3] = 255
    gradient = Image.fromarray(pixels)
    mask = Image.new("L", (width, height), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, width - 1, height - 1), radius=scaled(radius), fill=255
    )
    gradient.putalpha(mask)
    layer.alpha_composite(gradient, (x0, y0))


def build_content_layer(t):
    layer = Image.new(
        "RGBA", (DEMO_WIDTH * UI_SCALE, OVERLAY_HEIGHT * UI_SCALE), (0, 0, 0, 0)
    )
    draw = ImageDraw.Draw(layer)

    # Address field with a lock glyph, the fixed prefix and the typed account.
    draw.rounded_rectangle(
        scaled_box(URL_FIELD),
        radius=scaled(10),
        fill=(15, 19, 28, 255),
        outline=(44, 52, 70, 255),
        width=UI_SCALE,
    )
    icon = (135, 146, 168, 255)
    field_cy = (URL_FIELD[1] + URL_FIELD[3]) / 2.0 + 0.5
    lock_cx = URL_FIELD[0] + 17.0
    draw.rounded_rectangle(
        scaled_box((lock_cx - 5.5, field_cy - 3.5, lock_cx + 5.5, field_cy + 6.5)),
        radius=scaled(2.2),
        fill=icon,
    )
    draw.arc(
        scaled_box((lock_cx - 3.0, field_cy - 8.5, lock_cx + 3.0, field_cy + 0.5)),
        180,
        360,
        fill=icon,
        width=scaled(2.0),
    )
    mono = ui_font("mono", 20)
    text_x = URL_FIELD[0] + 31.0
    prefix_end = text_x + mono.getlength(GITHUB_PREFIX) / UI_SCALE
    draw.text(
        (scaled(text_x), scaled(field_cy)),
        GITHUB_PREFIX,
        font=mono,
        fill=(139, 149, 169, 255),
        anchor="lm",
    )
    typed = ACCOUNT[: typing_count(t)]
    draw.text(
        (scaled(prefix_end), scaled(field_cy)),
        typed,
        font=mono,
        fill=(238, 241, 247, 255),
        anchor="lm",
    )
    if caret_on(t):
        caret_x = prefix_end + mono.getlength(typed) / UI_SCALE + 2.0
        draw.rectangle(
            scaled_box((caret_x, URL_FIELD[1] + 5.0, caret_x + 2.0, URL_FIELD[3] - 4.0)),
            fill=(255, 176, 84, 255),
        )

    state = button_state_at(t)
    button_left, button_top, button_right, button_bottom = OPEN_BUTTON
    center_x, center_y = BUTTON_CENTER
    if state in ("hover", "opened"):
        margin = 4.0 if state == "hover" else 3.0
        color = (255, 176, 84, 50) if state == "hover" else (111, 227, 192, 40)
        draw.rounded_rectangle(
            scaled_box(
                (
                    button_left - margin,
                    button_top - margin,
                    button_right + margin,
                    button_bottom + margin,
                )
            ),
            radius=scaled(11.0 + margin),
            fill=color,
        )
    pressed = state == "pressed"
    shift = 1.0 if pressed else 0.0
    button_box = (
        button_left,
        button_top + shift,
        button_right,
        button_bottom + shift,
    )
    palettes = {
        "idle": ((255, 192, 112), (255, 176, 84)),
        "hover": ((255, 211, 150), (255, 188, 104)),
        "pressed": ((232, 139, 52), (219, 128, 42)),
        "opened": ((147, 241, 215), (111, 227, 192)),
    }
    draw_gradient_box(layer, button_box, 11.0, *palettes[state])
    sans = ui_font("sans", 16)
    label_y = center_y + (1.0 if pressed else 0.5)
    if state == "opened":
        ink = (8, 37, 29, 255)
        label = "Opened"
        label_width = sans.getlength(label) / UI_SCALE
        check_width = 10.0
        gap = 7.0
        start_x = center_x - (label_width + gap + check_width) / 2.0
        draw.text(
            (scaled(start_x), scaled(label_y)),
            label,
            font=sans,
            fill=ink,
            anchor="lm",
        )
        check_x = start_x + label_width + gap
        draw.line(
            [
                (scaled(check_x), scaled(label_y)),
                (scaled(check_x + 3.6), scaled(label_y + 3.8)),
                (scaled(check_x + 9.6), scaled(label_y - 4.6)),
            ],
            fill=ink,
            width=scaled(2.0),
            joint="curve",
        )
    else:
        draw.text(
            (scaled(center_x), scaled(label_y)),
            "Open GitHub",
            font=sans,
            fill=(22, 18, 12, 255),
            anchor="mm",
        )
    if CLICK_PRESS <= t < CLICK_PRESS + RIPPLE_TIME:
        progress = (t - CLICK_PRESS) / RIPPLE_TIME
        radius = 9.0 + 23.0 * progress
        ripple = Image.new("RGBA", layer.size, (0, 0, 0, 0))
        ImageDraw.Draw(ripple).ellipse(
            scaled_box(
                (
                    center_x - radius,
                    center_y - radius,
                    center_x + radius,
                    center_y + radius,
                )
            ),
            outline=(255, 255, 255, int(190.0 * (1.0 - progress))),
            width=scaled(2.2),
        )
        layer.alpha_composite(ripple)
    return layer.resize((DEMO_WIDTH, OVERLAY_HEIGHT), Image.Resampling.LANCZOS)


def build_cursor_layer(t):
    layer = Image.new(
        "RGBA", (DEMO_WIDTH * UI_SCALE, OVERLAY_HEIGHT * UI_SCALE), (0, 0, 0, 0)
    )
    alpha, x, y = pointer_state(t)
    if alpha > 0.01:
        draw = ImageDraw.Draw(layer)
        points = [
            (scaled(x + px * CURSOR_SCALE), scaled(y + py * CURSOR_SCALE))
            for px, py in CURSOR_SHAPE
        ]
        draw.polygon(points, fill=(248, 250, 252, 255))
        draw.line(
            points + [points[0]],
            fill=(11, 13, 18, 255),
            width=scaled(1.8),
            joint="curve",
        )
    return layer.resize((DEMO_WIDTH, OVERLAY_HEIGHT), Image.Resampling.LANCZOS), alpha


def compose_demo_frame(cat_image, t, bar_layer):
    frame = Image.new("RGBA", (DEMO_WIDTH, DEMO_HEIGHT), (0, 0, 0, 0))
    frame.alpha_composite(bar_layer, (0, 0))
    frame.alpha_composite(cat_image, (0, BAR_HEIGHT))
    frame.alpha_composite(apply_alpha(build_content_layer(t), ui_alpha_at(t)), (0, 0))
    cursor, cursor_alpha = build_cursor_layer(t)
    frame.alpha_composite(apply_alpha(cursor, cursor_alpha), (0, 0))
    return frame


# --- Frame output -----------------------------------------------------------


def to_image(canvas, downsample):
    if downsample > 1:
        height, width = canvas.shape[:2]
        canvas = canvas.reshape(
            height // downsample, downsample, width // downsample, downsample, 4
        ).mean(axis=(1, 3))
    alpha = canvas[..., 3:4]
    rgb = np.where(alpha > 1e-6, canvas[..., :3] / np.maximum(alpha, 1e-6), 0.0)
    rgba = np.concatenate([np.clip(rgb, 0.0, 1.0), np.clip(alpha, 0.0, 1.0)], axis=-1)
    return Image.fromarray((rgba * 255.0 + 0.5).astype(np.uint8))


def save_webp(frames, path, quality):
    frames[0].save(
        path,
        format="WEBP",
        save_all=True,
        append_images=frames[1:],
        duration=int(round(1000 / FRAME_RATE)),
        loop=0,
        quality=quality,
        method=6,
        minimize_size=True,
        background=(0, 0, 0, 0),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--model-dir", type=Path, default=DEFAULT_MODEL_DIR)
    parser.add_argument("--dll", type=Path, default=DEFAULT_DLL)
    parser.add_argument("--out-dir", type=Path, default=Path("website/assets"))
    parser.add_argument("--supersample", type=int, default=2)
    args = parser.parse_args()

    core = load_core(args.dll)
    model = Model(core, args.model_dir, args.supersample)
    if (model.canvas_width, model.canvas_height) != (CAT_WIDTH, CAT_HEIGHT):
        raise SystemExit("the browser demo layout expects the 612x354 standard model canvas")
    resources = args.model_dir / "resources"
    background = load_premultiplied(resources / "background.png")
    key_images = {}
    for folder in sorted(resources.glob("*-keys")):
        for path in sorted(folder.glob("*.png")):
            key_images[path.stem] = load_premultiplied(path)
    missing = [name for name in TYPING_KEYS if name not in key_images]
    if missing:
        raise SystemExit(f"missing key images: {', '.join(sorted(set(missing)))}")

    bar_layer = make_bar_layer()
    frame_count = int(round(LOOP_SECONDS * FRAME_RATE))
    cat_frames = []
    demo_frames = []
    for index in range(frame_count):
        t = index / FRAME_RATE
        moment = moment_at(t)
        model.apply(moment)
        cat_image = to_image(
            model.render(moment, background, key_images), args.supersample
        )
        cat_frames.append(cat_image)
        demo_frames.append(compose_demo_frame(cat_image, t, bar_layer))
        if (index + 1) % 20 == 0:
            print(f"rendered {index + 1}/{frame_count} frames", flush=True)

    moment = moment_at(POSTER_TIME)
    model.apply(moment)
    cat_poster = to_image(
        model.render(moment, background, key_images), args.supersample
    )
    demo_poster = compose_demo_frame(cat_poster, POSTER_TIME, bar_layer)

    args.out_dir.mkdir(parents=True, exist_ok=True)
    cat_webp = args.out_dir / "bongo-cat.webp"
    cat_idle = args.out_dir / "bongo-cat-idle.png"
    demo_webp = args.out_dir / "bongo-cat-demo.webp"
    demo_idle = args.out_dir / "bongo-cat-demo-idle.png"
    print("saving animations...", flush=True)
    save_webp(cat_frames, cat_webp, 88)
    save_webp(demo_frames, demo_webp, 92)
    cat_poster.save(cat_idle, format="PNG", optimize=True)
    demo_poster.save(demo_idle, format="PNG", optimize=True)
    for path in (cat_webp, cat_idle, demo_webp, demo_idle):
        print(f"wrote {path} ({path.stat().st_size} bytes)")
    print(f"{frame_count} frames at {FRAME_RATE} fps")


if __name__ == "__main__":
    main()
