# Studio functional description

The studio prepares pictures for the Waveshare 7.3inch e-Paper (F) on the Luckfox Lyra Zero W. The panel is **800 × 480** and shows **seven inks**: black, white, green, blue, red, yellow, orange.

Two questions drive the application. They share the same panel palette and the same export format, and they stay separate in the window.

## Shared facts

The driver [`screen_sw`](../screen_sw/README.md) packs canonical RGB:

| Ink | Driver RGB | Code |
| --- | --- | --- |
| Black | 0, 0, 0 | `0x0` |
| White | 255, 255, 255 | `0x1` |
| Green | 0, 255, 0 | `0x2` |
| Blue | 0, 0, 255 | `0x3` |
| Red | 255, 0, 0 | `0x4` |
| Yellow | 255, 255, 0 | `0x5` |
| Orange | 255, 128, 0 | `0x6` |

Those RGB values are only the language of the driver. They do not describe the inks.

### Reflected light and emitted light

The panel **absorbs and reflects** light. The monitor **emits** it. An ink therefore has no colour of its own, only a reflectance: the share of the room light that it sends back. The studio follows these rules:

1. Each ink is stored as a reflectance relative to the paper, so paper is 100 %.
2. Dots side by side average their **reflected light**. Mixing, error diffusion and resizing are done in linear light, never on sRGB codes.
3. The picture is compared relative to its own white, because the eye adapts to the paper of the panel.
4. A light is chosen only to draw the panel on the monitor. It never changes the exported file.
5. A preview smaller than 800 × 480 is reduced by averaging light, so the dots blend as they do at reading distance.

The full model, the measurements and the history are in [`doc/eink-colour-model.md`](../doc/eink-colour-model.md).

### Two values for each ink

- **Reflectance**, used to choose dots. It comes from the [panel datasheet](https://files.waveshare.com/upload/d/db/7.3inch_e-Paper_%28F%29_Specification.pdf), section 8-1, measured with an instrument. White reflects 41 % of the light, and the contrast is about 12.
- **Look in the photo**, used for the "as photographed" view. It comes from [`20261224_102932.jpg`](../screen_real_feedback/20261224_102932.jpg). Each ink is divided by the paper light at its own position, because the photo is darker on the right. It includes glare and the rendering of the phone.

| Ink | Datasheet L\*a\*b\* | Look in the photo, sRGB |
| --- | --- | --- |
| Black | 17.6, 8.3, -8.9 | 56, 52, 64 |
| White | 70.6, -0.4, 2.4 | 175, 153, 146 |
| Green | 38.3, -26.0, 13.4 | 68, 93, 85 |
| Blue | 28.0, 9.2, -25.0 | 74, 71, 105 |
| Red | 37.6, 35.9, 17.4 | 134, 67, 60 |
| Yellow | 65.5, -6.7, 46.4 | 170, 120, 74 |
| Orange | 44.4, 30.0, 24.9 | 141, 73, 63 |

Both sets live in [`palettes/panel_feedback.json`](palettes/panel_feedback.json). The **Panel palette** group can switch the ink values to the photo, relative to its white. A palette file without `lab` values uses its photo colours for both.

### Views

| Light | Meaning |
| --- | --- |
| As the eye sees it | The eye has adapted, so the paper looks white. Best for comparing with the picture. |
| As photographed | The room and phone of the panel photo. Best for comparing with that photo. |
| Beside a white sheet | True darkness of the panel next to a perfect white under the same light. |

The left side shows the fitted picture, the original, the closest colours the inks can reach, or a photo of the real panel.

## Question 1 — Designed image

**From a given designed image such as [`screen_sw/assets/demo.png`](../screen_sw/assets/demo.png), the preview should represent the colour result like [`screen_real_feedback/20261224_102932.jpg`](../screen_real_feedback/20261224_102932.jpg).**

A designed image is already drawn with the seven driver colours, or with pixels close to those colours. `demo.png` is the reference: colour bars, title, and solid shapes.

The studio must:

1. Recognise that the picture is designed artwork.
2. Fit it to 800 × 480 without photo tone or dithering.
3. Map each pixel to the nearest driver ink.
4. Show the left view as the fitted drawing in driver colours.
5. Show the right view as the same drawing painted with the real inks, under the chosen light.
6. Keep the seven inks solid. A red circle stays red. A green square stays green. There is no speckle.

The right preview is the answer to this question. To check it, load a photo of the panel: it appears on the left, and the light changes to **As photographed**.

Export still writes the PPM in driver colours. Sending that PPM to the panel is what produces the photographed result.

### Designed-image controls

The **1. Designed image** group shows only:

- Fit: Cover, Contain, Stretch. Contain is the default for this workflow, so a drawing is not cropped.
- Rotate portrait pictures.

Tone and dither controls stay hidden. They would break solid inks.

## Question 2 — Photograph

**From another loaded image, choose the parameters to match the tonal parameters, be able to fit them, then write the result image that can be sent to the screen to have that result.**

A photograph, a scan, or any picture that is not seven-colour artwork needs a different path. The panel cannot show continuous colour. The studio finds the dots whose reflected light comes closest to the picture, and writes them as the file that `screen_sw` displays.

The steps are:

1. **Fit** the picture to 800 × 480. Cover crop is the default. The rotation tag of phone pictures is applied.
2. **Tone**: shadow detail, brightness, contrast, saturation, gamma, sharpen.
3. **Reach**: bring each colour to the closest one that a mix of the seven inks can send back. A vivid colour gives up brightness first and hue last.
4. **Dither** by spreading the error as an amount of light. Stucki with a serpentine scan is the default.
5. **Score** the result against the fitted picture, after the blur of the eye.
6. **Export** an 800 × 480 PPM in driver colours, with a `.preview.png` beside it in the chosen light.

### Auto fit

Auto fit runs when a photograph is opened, and from its button. It searches shadow detail, gamma, contrast and saturation for the lowest cost. The cost adds the colour difference, twice the lost local detail, and a smaller share for overall lightness, because the eye adapts to a paler picture more easily than it forgives lost detail. These weights are a choice, not a measurement. The operator can adjust the sliders afterwards.

### Closeness

- **Colour distance**: mean OKLab distance. 0 is identical.
- **Detail kept**: share of the local light and dark detail that survives.

A dark or very vivid picture cannot reach 0: the black ink still reflects light, and the inks are muted.

### Shadow detail

The black ink is the darkest the panel can do. At 0, tones darker than it all become black. At 1, every dark tone stays distinct, but the picture is paler.

### Photograph controls

- **Auto fit**, with the colour distance and the detail kept.
- **Fit**: Cover, Contain, Stretch, rotate.
- **Tone**: shadow detail, brightness, contrast, saturation, gamma, sharpen.
- **Dither**: method, serpentine scan, error strength.
- **Reset photograph defaults**: restore tone and dither without changing the fit.

## Window grouping

The left column is ordered as the two questions:

1. **Two questions**: pick **1. Designed image** or **2. Photograph**. Opening a file selects the workflow automatically. Seven-colour artwork opens as a designed image. Other pictures open as photographs. The operator can switch afterwards.
2. **The controls of the selected question only.** Designed image shows fit. Photograph shows fit, tone and dither.
3. **Device**: the URL that receives the picture.
4. **View**: light, left side, and the panel photo to compare with.
5. **Panel palette**: shared. Ink values, photo colours, JSON load and save.

The centre shows the chosen left side and the panel preview on the right.

The top bar opens a picture, exports the PPM for the panel, and sends it to the device.

## Send to device

**Send to device** posts the PPM to the device URL, without writing a file. The window stays usable during the refresh, about 35 s. The status then gives the answer of the device: picture shown, or the reason of the refusal, such as the 180 s rest between refreshes.

## Stored settings

The device URL and the folder of the last opened picture are kept in `~/.config/epd-studio/settings.json`. **Open picture** starts in that folder. The demo loaded at start does not change it.

## Inputs and outputs

| Item | Role |
| --- | --- |
| PNG, JPEG, BMP, PPM, WebP, GIF | Source picture |
| `demo.png` | Designed-image reference |
| `panel_7in3_F_datasheet.pdf`, section 8-1 | Ink reflectance reference |
| `20261224_102932.jpg` | Reference for the photographed look |
| Right preview | Expected look on the panel |
| `*_800x480.ppm` | File for `screen_sw`. Send to device posts the same content |
| `*_800x480.preview.png` | Same result in the chosen light |

## GUI test MCP

The studio embeds an MCP server so a test can launch the window, query status, activate named elements, and take a screenshot.

`epd-studio --mcp` speaks MCP on stdin/stdout, one JSON message per line. The running GUI also listens on `$XDG_RUNTIME_DIR/epd-studio-gui.sock`.

Typical checks:

1. Launch the studio and inspect status. Opening `demo.png` should report workflow `designed`.
2. Activate `open_panel_photo` with the path of the panel photo, then take a screenshot. The two sides should look alike.
3. Open a photograph. `gui_inspect` reports `colour_distance` and `detail_kept`. Activate `auto_fit`, `light_view` or `left_view`, then screenshot again.
4. Export a PPM by path and confirm the status text.
5. Activate `device_url` with a value, then `send_to_device`. The status changes when the device answers.

Set `XDG_CONFIG_HOME` to a test folder to leave the settings of the user alone.

Native file dialogs are skipped in tests: `gui_open` and `gui_export` take paths.

## Command line

```bash
cargo run --release -- convert \
  --input ../screen_sw/assets/demo.png \
  --ppm demo_800x480.ppm \
  --preview demo_800x480.preview.png \
  --mode designed
```

`--mode auto` is the default. `--mode photograph` forces the second workflow. `--auto-fit` searches the tones. `--view photo|eye|beside-white` chooses the light of the preview PNG. `--inks datasheet|photo` chooses the ink values.

`epd-studio chart calibration_800x480.ppm` writes a chart for measuring the inks: every patch is surrounded by paper, and each ink appears twice.

## Show the PPM on the panel

Use **Send to device**, or send an exported file:

```bash
curl --data-binary @picture_800x480.ppm http://<board>:8080/image
```

A full refresh takes about 35 s. Wait at least 180 s before the next refresh, and leave the panel asleep afterwards.

## Limits

- The datasheet gives typical values at 24 °C. A given panel can differ, and electronic paper changes with temperature.
- The datasheet does not name its reference light. The studio treats the L\*a\*b\* white as the monitor white.
- Light spreading sideways inside the panel is not modelled. It could make fine dots look slightly darker or more blended than the preview.
- Red and orange are almost the same in the photo, but clearly different in the datasheet. A photo of the calibration chart in even light would settle it for this panel.
- The inks cannot show some colours. Bright cyan comes out pale, because green and blue inks only reach a dark teal.
- Designed-image mapping assumes the drawing uses the seven driver colours. A photograph forced into that workflow will posterise.
