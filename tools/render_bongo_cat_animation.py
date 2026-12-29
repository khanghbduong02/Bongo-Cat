"""Render the real BongoCat model frames for the download website.

This is an offline developer tool, not part of the app. It drives the bundled
Live2D model through the vendored Cubism Core DLL with the same parameters,
breath, eye blink and pressed-key overlays the app uses, rasterizes the model's
drawables on the CPU and writes:

- `assets/bongo-cat.webp`: a 6 s seamless loop (keyboard presses A, S, D and a
  mouse click, with the real idle breath and blink), transparent background;
- `assets/bongo-cat-idle.png`: one resting frame for reduced-motion visitors.

Requirements: Python 3 with `numpy` and `Pillow`, and the Windows Cubism Core
DLL from `vendor/cubism`. Run from the repository root:

    python tools/render_bongo_cat_animation.py

The default output directory is `website/assets`. The rasterizer follows the
app's Windows renderer: premultiplied alpha, straight-up bilinear sampling, one
canvas-sized mask buffer per masked drawable (mask drawables drawn at opacity
1), normal blend and the model's render order; the background and each pressed
key image are full-canvas quads under and over the model.
"""

import argparse
import ctypes
import math
from pathlib import Path

import numpy as np
from PIL import Image

DEFAULT_MODEL_DIR = Path("resources/models/standard")
DEFAULT_DLL = Path(
    "vendor/cubism/5-r.5/Core/dll/windows/x86_64/Live2DCubismCore.dll"
)

# Clip timing: a 6 s loop whose breath periods divide the length, and a blink
# every 3 s (the app's 180 ms closed time).
LOOP_SECONDS = 6.0
FRAME_RATE = 20
BLINK_PERIOD = 3.0
BLINK_CLOSED = 0.18

# Reference breath from the app, with periods scaled to divide the loop.
BREATH = [
    ("ParamAngleX", 15.0, 6.0),
    ("ParamAngleY", 8.0, 3.0),
    ("ParamAngleZ", 10.0, 6.0),
    ("ParamBodyAngleX", 4.0, 12.0),
    ("ParamBreath", 0.5, 3.0),
]
BREATH_WEIGHT = 0.5

# Press windows: (start, end) of A, S, D on the keyboard and a mouse click.
KEY_A = (0.60, 1.05)
KEY_S = (1.25, 1.70)
KEY_D = (1.90, 2.35)
MOUSE_CLICK = (3.25, 3.70)
PAW_RAMP = 0.08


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
        left, right, mouse_left, right_click, _keys, t = moment
        self.reset_defaults()
        self.set_normalized("CatParamLeftHandDown", left)
        self.set_normalized("CatParamRightHandDown", right)
        self.set_normalized("ParamMouseLeftDown", mouse_left)
        self.set_normalized("ParamMouseRightDown", right_click)
        for name, peak, period in BREATH:
            if name == "ParamBreath":
                target = 0.5 + 0.5 * math.sin(2.0 * math.pi * t / period)
            else:
                target = peak * math.sin(2.0 * math.pi * t / period)
            self.add(name, target * BREATH_WEIGHT)
        closed = (t % BLINK_PERIOD) < BLINK_CLOSED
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
        for name in moment[4]:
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


def pulse(t, window):
    start, end = window
    if start <= t < end:
        return min(1.0, (t - start) / PAW_RAMP)
    if end <= t < end + PAW_RAMP:
        return 1.0 - (t - end) / PAW_RAMP
    return 0.0


def moment_at(t):
    """One moment of the loop: (left, right, mouse_left, right_click, keys, t)."""
    left = max(pulse(t, KEY_A), pulse(t, KEY_S), pulse(t, KEY_D))
    right = pulse(t, MOUSE_CLICK)
    keys = []
    for window, name in [(KEY_A, "KeyA"), (KEY_S, "KeyS"), (KEY_D, "KeyD")]:
        if window[0] <= t < window[1]:
            keys.append(name)
    return (left, right, right, 0.0, keys, t)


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


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--model-dir", type=Path, default=DEFAULT_MODEL_DIR)
    parser.add_argument("--dll", type=Path, default=DEFAULT_DLL)
    parser.add_argument("--out-dir", type=Path, default=Path("website/assets"))
    parser.add_argument("--supersample", type=int, default=2)
    args = parser.parse_args()

    core = load_core(args.dll)
    model = Model(core, args.model_dir, args.supersample)
    resources = args.model_dir / "resources"
    background = load_premultiplied(resources / "background.png")
    key_images = {}
    for folder in sorted(resources.glob("*-keys")):
        for path in sorted(folder.glob("*.png")):
            key_images[path.stem] = load_premultiplied(path)

    frame_count = int(round(LOOP_SECONDS * FRAME_RATE))
    frames = []
    for index in range(frame_count):
        t = index / FRAME_RATE
        moment = moment_at(t)
        model.apply(moment)
        canvas = model.render(moment, background, key_images)
        frames.append(to_image(canvas, args.supersample))
    poster_t = 2.70
    moment = moment_at(poster_t)
    model.apply(moment)
    poster = to_image(model.render(moment, background, key_images), args.supersample)

    args.out_dir.mkdir(parents=True, exist_ok=True)
    webp = args.out_dir / "bongo-cat.webp"
    poster_png = args.out_dir / "bongo-cat-idle.png"
    frames[0].save(
        webp,
        format="WEBP",
        save_all=True,
        append_images=frames[1:],
        duration=int(round(1000 / FRAME_RATE)),
        loop=0,
        quality=88,
        method=6,
        minimize_size=True,
        background=(0, 0, 0, 0),
    )
    poster.save(poster_png, format="PNG", optimize=True)
    print(f"wrote {webp} ({webp.stat().st_size} bytes, {frame_count} frames)")
    print(f"wrote {poster_png} ({poster_png.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
