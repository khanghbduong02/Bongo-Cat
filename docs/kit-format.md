# Picture kit format

A picture kit is a folder or a `.bckit` file with a character and its input
style. The app validates it before use; the same format is used by the kit
editor and the future AI helper.

## Folder layout

```text
my-cat/
  kit.json
  poses/
    idle.png
    left-paw.png
    right-paw.png
    both-paws.png
    blink.png          optional
    mouth-open.png     optional
  input/
    keyboard.png       optional
    mouse.png          optional
```

All paths are relative and use `/`. Keep files inside the kit folder. Hidden
files, `..`, drive letters, backslashes and Windows reserved names are not
allowed. Only PNG pictures are accepted.

## kit.json

```json
{
  "schema_version": 1,
  "name": "Mochi",
  "author": "Sugar",
  "description": "Orange cat with a white chest",
  "poses": {
    "idle": "poses/idle.png",
    "left_paw": "poses/left-paw.png",
    "right_paw": "poses/right-paw.png",
    "both_paws": "poses/both-paws.png",
    "blink": "poses/blink.png"
  },
  "input": {
    "style": {
      "theme": "classic",
      "key_color": "#f4f4f5",
      "glow_color": "#ff7aa8",
      "label_color": "#2b2b31",
      "mouse_color": "#f4f4f5",
      "background_color": "#00000000",
      "key_shape": "rounded",
      "glow_strength": 60,
      "key_gap_percent": 8,
      "corner_roundness_percent": 18,
      "opacity_percent": 100,
      "size_percent": 100
    },
    "keyboard": {
      "visible": true,
      "size": "60",
      "show_function_row": false,
      "show_number_row": true,
      "gaming_cluster": false,
      "placement": { "x_percent": 5, "y_percent": 48, "width_percent": 78 }
    },
    "mouse": {
      "visible": true,
      "placement": { "x_percent": 84, "y_percent": 56, "width_percent": 13 }
    },
    "mapping": {
      "split_x_percent": 50,
      "pin_wasd_left": true,
      "overrides": {}
    },
    "show_key_labels": true
  }
}
```

`schema_version`, `name`, `poses` and `input` are required. The four named pose
pictures are required; `blink`, `mouth_open`, `author`, `description` and
`custom_picture` may be omitted. The style is stored fully resolved: every
field shown under `input.style` is required, so a kit looks the same on every
machine. Unknown fields, other schema versions and out-of-range values are
refused. The example above is checked by the test suite.

## Art guide

| Picture | Recommended | Minimum before a warning |
| --- | --- | --- |
| Pose (`idle`, paws) | 1024 × 1024 PNG with transparency | 512 × 512 |
| Input picture (keyboard, mouse) | 1024 px wide PNG with transparency | 256 px |

- Use PNG with an alpha channel and a transparent background.
- All pose pictures in one kit must have the same width and height.
- Small, opaque or RGB-only pictures import with a warning. They never block.
- A custom keyboard picture should match its template shape: 60% is 15:5 (3:1),
  65% is 16:5 (3.2:1), 75% is 16:6 (2.67:1), TKL is 18.25:6 (3.04:1) and full
  is 22.5:6 (3.75:1). A custom mouse picture should match 100:140 (5:7).

## Input layer

- **Themes:** `classic`, `dark`, `light`, `neon`, `retro`, `minimal`. Any style
  field can differ from the theme preset: colors (`#rrggbb` or `#rrggbbaa`),
  key shape (`square`, `rounded`, `pill`), glow strength (0–100), key gap
  (0–50%), corner roundness (0–50%), opacity (1–100%) and size (25–400%).
- **Keyboard sizes:** `60`, `65`, `75`, `tkl`, `full`. 60% and 65% have no
  function row. `show_function_row` affects 75%, TKL and full. The number-row
  toggle hides only the main number row. `gaming_cluster` shows only W, A, S,
  D, Shift, Ctrl and Space in a compact frame.
- **Custom input pictures:** `input.keyboard.custom_picture` and
  `input.mouse.custom_picture` replace the drawn backplate. The app still draws
  the fixed key zones, glow and labels on top. Hiding a row removes its zones;
  it does not move the other keys or change the keyboard's shape, so a picture
  of a real keyboard stays aligned.
- **Mouse zones:** left and right buttons, wheel, back and forward buttons.
- **Layer placement:** `x_percent` and `width_percent` are relative to canvas
  width; `y_percent` is relative to canvas height. Height follows the template
  shape, so pictures are not stretched. Visible layers must stay inside the
  pose canvas; a wide pose picture may need a smaller or higher placement.
- **Drawing order:** layers are drawn back to front: the input base (a custom
  picture, or the product's board with key and mouse caps), the pose picture,
  then the product's zone tints over custom input pictures, pressed glow and key
  labels. The pose art sits over the keyboard so the cat's paws show on the
  keys, while glow and labels stay readable above the art. `opacity_percent`
  scales every input layer, custom pictures included; `key_gap_percent` and
  `corner_roundness_percent` shape the product-drawn caps, zone tints, glow and
  labels.
- **Paw mapping:** the split line defaults to 50% of the keyboard width. Keys
  left of it move the left paw, keys on or right of it move the right paw. W, A,
  S and D stay on the left paw unless `pin_wasd_left` is off. `overrides` maps
  a key name such as `"KeyW"` to `"left"` or `"right"`. Mouse left button is
  the left paw; all other mouse buttons and the wheel are the right paw.

## Saving and sharing

Saving writes one `.bckit` file: a standard ZIP (no ZIP64) with `kit.json`
first and the referenced pictures. Entries are sorted, use fixed timestamps and
Unix mode `0644`, so the same kit writes the same bytes on Windows and macOS
and can be checked, backed up or sent to a friend.

Import limits: images up to 4096 px, JSON up to 256 KiB, each file up to
16 MiB, content up to 64 MiB, at most 64 files, archive up to 96 MiB.
Encrypted archives, symbolic links, repeated entry names and unsafe paths
(including `..`, absolute paths and backslashes) are refused.
