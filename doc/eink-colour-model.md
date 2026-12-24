# From an RGB picture to seven inks: model, research and history

This document explains how the studio links an ordinary RGB picture to what the Waveshare 7.3inch e-Paper (F) shows. It records the current model, the measurements behind it, what was tried before, and what is still unknown.

- For how to use the application, see [`studio/FUNCTIONAL.md`](../studio/FUNCTIONAL.md).
- Last update: 24 December 2026.
- **Status: calculated, not yet confirmed on the panel.** No picture made with the current model has been photographed on the panel. The only panel photos show `demo.png`, sent in solid driver colours.

## Contents

1. [The problem](#1-the-problem)
2. [Current model](#2-current-model)
3. [Where the ink values come from](#3-where-the-ink-values-come-from)
4. [History](#4-history)
5. [Results](#5-results)
6. [Choices that are not measurements](#6-choices-that-are-not-measurements)
7. [Known limits and open questions](#7-known-limits-and-open-questions)
8. [Reproduce the analysis](#8-reproduce-the-analysis)
9. [Log of changes](#9-log-of-changes)

## 1. The problem

An RGB picture describes light **emitted** by a monitor. The panel emits nothing. It **absorbs** part of the room light and **reflects** the rest. Three consequences follow:

- An ink has no colour of its own. It has a reflectance, and its colour appears only under a light.
- The panel is never as bright or as dark as a monitor. Its white reflects 41 % of the light, and its black still reflects about 2 %.
- There are only seven inks. Every other colour is a mix of dots, blended by the eye.

The PPM sent to the driver uses pure colours such as 255, 0, 0 for red. Those are only codes for the driver. They do not describe the inks.

Two questions must be answered:

- **A.** Given a file, what will the panel look like?
- **B.** Given a picture, which file brings the panel closest to it?

## 2. Current model

```text
picture ──► fit 800 × 480 ──► tone ──► lift shadows ──► nearest reachable colour ──► dither ──► ink codes
                 │                                                                                 │
                 │                                                   ┌── driver colours ──► PPM ◄──┤
                 └────────────► score ◄── reflected light, blurred ◄─┤                             │
                                                                     └── chosen light ──► preview ◄┘
```

### 2.1 Ink reflectance

Each ink is stored in linear RGB, divided by the reflectance of the paper. Paper is therefore 1, 1, 1.

$$\rho_i = \frac{\mathrm{Lab2RGB}(L^*_i, a^*_i, b^*_i)}{\mathrm{Lab2RGB}(L^*_{white}, a^*_{white}, b^*_{white})}$$

| Ink | L\*, a\*, b\* | Reflectance relative to paper (linear R, G, B) | Same, as the eye sees it (sRGB) |
| --- | --- | --- | --- |
| Black | 17.6, 8.3, -8.9 | 0.073, 0.050, 0.100 | 76, 63, 89 |
| White | 70.6, -0.4, 2.4 | 1.000, 1.000, 1.000 | 255, 255, 255 |
| Green | 38.3, -26.0, 13.4 | 0.069, 0.310, 0.145 | 74, 151, 106 |
| Blue | 28.0, 9.2, -25.0 | 0.095, 0.121, 0.356 | 87, 97, 161 |
| Red | 37.6, 35.9, 17.4 | 0.682, 0.114, 0.124 | 215, 95, 99 |
| Yellow | 65.5, -6.7, 46.4 | 0.990, 0.850, 0.169 | 254, 237, 114 |
| Orange | 44.4, 30.0, 24.9 | 0.834, 0.210, 0.135 | 235, 126, 103 |

Code: `Palette::new` in [`palette.rs`](../studio/src/palette.rs).

### 2.2 Mixing dots

From a distance, the eye receives the average of the light reflected by neighbouring dots:

$$\rho_{mix} = \sum_i w_i\,\rho_i \qquad w_i \ge 0,\ \sum_i w_i = 1$$

This holds for **linear** light only. Half white and half black dots give sRGB 188, not 128. Averaging sRGB codes, or OKLab values, gives the wrong brightness.

It follows that all colours the panel can reach form a convex solid whose corners are the inks. Measured with the datasheet inks, that solid contains only **6 % of the sRGB codes**. Most colours of a picture must therefore be moved.

### 2.3 Which picture colour is wanted

The picture is taken relative to its own white, and the panel relative to its paper. This assumes that the eye adapts to the paper.

Shadows need a decision, because the picture goes down to 0 and the black ink does not. In OKLab, with shadow detail *s* from 0 to 1:

$$c' = c + s\,(1 - L_c)\,c_{black}$$

- *s* = 0 keeps the true lightness. Everything darker than the black ink becomes black.
- *s* = 1 fits the whole range between black ink and paper. All tones stay distinct, but the picture is paler.

Code: `reachable_target` in [`dither.rs`](../studio/src/dither.rs).

### 2.4 Moving a colour into reach

A colour inside the solid is kept. A colour outside is moved to the point of the surface with the lowest cost:

$$d^2 = (1 - 0.5k)\,\Delta L^2 + \Delta C^2 + (1 + 5k)\,\Delta H^2 \qquad k = \min(1, C / 0.06)$$

ΔL is the lightness difference, ΔC the difference along the wanted hue, and ΔH the difference across it, all in OKLab. A vivid colour gives up brightness first and hue last. For greys, *k* is 0 and the distance is the ordinary one.

The result is stored in a table of 33 × 33 × 33 colours and interpolated. Code: [`gamut.rs`](../studio/src/gamut.rs).

### 2.5 Dithering

Each pixel takes the ink with the nearest reflectance in linear RGB. The remaining difference is an amount of light, and it is passed to the neighbours. The default is Stucki, with alternating scan direction. Bayer builds a list of 32 inks with the right average, and picks one by position.

An automatic test checks that the dots reflect the same average light as the target, within 0.025, for four colours and four methods.

### 2.6 Drawing the panel on a monitor

A light is needed to turn a reflectance back into a monitor colour. It never changes the exported file.

| View | Colour drawn for each ink |
| --- | --- |
| As the eye sees it | Reflectance relative to paper. Paper is drawn as monitor white. |
| As photographed | Look of the ink in the panel photo, section 3.2. |
| Beside a white sheet | Absolute reflectance. Paper is drawn at 41 %. |

A preview smaller than 800 × 480 is reduced by averaging linear light. Before this, dots were skipped, and the monitor did not blend them as the eye does.

### 2.7 Score and Auto fit

Picture and result are compared in OKLab, each relative to its white, after a blur of 1.5 panel pixels. The panel pixel is 0.2 mm wide.

- **Colour distance**: mean OKLab distance.
- **Detail kept**: how much of the local lightness variation of the picture is found in the result. "Local" means compared with a blur of 12 pixels.
- **Cost**, minimised by Auto fit:

$$cost = 0.35\,|\Delta L| + |\Delta ab| + 2\,|\Delta detail|$$

Auto fit searches shadow detail, gamma, contrast and saturation. It works on a 200 × 120 copy without dithering, because dithering reproduces its target. It lowers the **cost**, so the colour distance alone can be higher than with other settings. Code: [`score.rs`](../studio/src/score.rs).

## 3. Where the ink values come from

### 3.1 Datasheet: used to choose inks

The [panel datasheet](https://files.waveshare.com/upload/d/db/7.3inch_e-Paper_%28F%29_Specification.pdf), section 8-1, gives L\*a\*b\* for each ink at 24 °C, measured with a Konica Minolta CM-25cG. The stated tolerance is ΔE2000 4 to 7, depending on the ink. The values were read from an image of the page, because the text layer of the PDF contains recognition errors.

Consistency check: L\* 70.6 corresponds to a reflectance of 41.6 %, and the same page states 41 %. The black value gives a contrast of 17, while the page states 12 typical and 9 minimum. Real blacks may therefore be lighter than the model says.

### 3.2 Panel photo: used for the "as photographed" view

![Sample positions on the panel photo](images/photo_samples.png)

*Pink squares: ink samples. Blue circles: paper samples kept. Red circles: paper samples rejected.*

The light in [`20261224_102932.jpg`](../screen_real_feedback/20261224_102932.jpg) is uneven. The same paper goes from about 167, 141, 132 at the top left to 120, 119, 111 at the bottom right of this picture. Ink colours cannot be read directly.

Method:

1. Apply the rotation tag of the phone, and decode sRGB to linear light.
2. Sample bare paper at 39 places. Fit a second-degree surface to the logarithm of its brightness. Three samples were more than 12 % away and were dropped. The largest remaining error is 10 %.
3. Divide each ink sample by the paper brightness **at its own position**.
4. Keep the median for each ink, and draw it under the light of the open paper, 175, 153, 146.

### 3.3 Do the two sources agree?

Values are relative to paper, in sRGB. Distances are in OKLab.

| Ink | Photo, light corrected | Datasheet | Distance | Distance with 6 % glare |
| --- | --- | --- | --- | --- |
| Black | 85, 92, 116 | 76, 63, 89 | 0.090 | 0.026 |
| Green | 102, 159, 152 | 74, 151, 106 | 0.074 | 0.044 |
| Blue | 111, 124, 186 | 87, 97, 161 | 0.087 | 0.031 |
| Red | 196, 117, 110 | 215, 95, 99 | 0.053 | 0.040 |
| Yellow | 248, 201, 135 | 254, 237, 114 | 0.102 | 0.099 |
| Orange | 207, 126, 115 | 235, 126, 103 | 0.052 | 0.064 |

The last column assumes that the glass adds the same veil of light everywhere. The best value for this photo is 6.2 % of the paper light. This one number explains most of the gap for black, green and blue.

It does not explain **yellow**, which is more orange in the photo than in the datasheet. The cause is unknown. It could be the phone, the room light, or this panel.

**Red and orange** are 0.030 apart in the photo and 0.083 in the datasheet. This is one reason why the datasheet is preferred for choosing inks. The other is that a photo includes glare and the colour processing of the phone.

## 4. History

All steps date from 24 December 2026.

### Step 1. First palette, from the first photo

Ink colours were read directly from `20261224_102143.jpg`. Reflections made black too light.

### Step 2. Second palette, from a cleaner photo

Colours were read from `20261224_102932.jpg`. The bars gave the inks and the open paper gave white.

| Ink | Step 1 | Step 2 | Step 4, light corrected |
| --- | --- | --- | --- |
| Black | 69, 69, 74 | 43, 42, 51 | 56, 52, 64 |
| White | 169, 155, 145 | 175, 153, 146 | 175, 153, 146 |
| Green | 57, 77, 56 | 57, 80, 63 | 68, 93, 85 |
| Blue | 61, 62, 93 | 64, 66, 97 | 74, 71, 105 |
| Red | 115, 61, 50 | 110, 57, 48 | 134, 67, 60 |
| Yellow | 137, 105, 61 | 139, 106, 61 | 170, 120, 74 |
| Orange | 117, 68, 53 | 111, 61, 53 | 141, 73, 63 |

**Mistake found later:** the bars are at the dim edge, while white came from brighter paper. All inks were therefore too dark relative to white.

The first model used these photo colours for everything. It is kept in [`archive/oklab_model/`](archive/oklab_model/). It:

- stretched the lightness of the picture between its darkest and lightest pixel;
- limited colourfulness to that of the most colourful ink, whatever the hue;
- chose inks and spread the error in OKLab, with lightness counted at 0.38.

**What went wrong:** in photograph mode, the green of `demo.png` became beige, yellow became almost white, and orange became tan.

### Step 3. Prototype: linear light

A prototype changed the mixing only, and kept the palette of step 2. It spread the error in linear light, and first moved each colour to the nearest reachable one. The error is the mean OKLab distance to a target that keeps the shadows.

| Picture | First model | Prototype |
| --- | --- | --- |
| `demo` | 0.091 | 0.086 |
| `mendhak-Red_Acer` | 0.042 | 0.019 |
| `mendhak-Bluebells` | 0.039 | 0.029 |
| `manuej-Vor` | 0.063 | 0.050 |

The prototype aims at that same target, so the comparison favours it. The prototype program was not kept.

Findings:

- **Linear light is the right space for mixing.** The dithered result came within 0.001 of its continuous target when that target was the strict nearest colour.
- **Strict nearest colour is not enough.** Dark photos became almost entirely black. This led to the shadow detail setting.
- **Equal weights lose the hue.** Pure green became brown. This led to the weighted distance of section 2.4.

### Step 4. Reflectance model, current

The reminder that the panel absorbs light while the monitor emits it changed the structure:

- the datasheet values were found and became the ink reflectances;
- the photo was corrected for its light and kept for one view only;
- the light became a separate choice, applied only when drawing;
- hue protection, score and Auto fit were added.

**Tuning of the hue weights.** Raising the hue weight alone made colours grey. Letting vivid colours lose brightness worked better:

| Weights: lightness, chroma, hue | Pure green becomes | Hue shift |
| --- | --- | --- |
| 1, 0.6, 4 | 199, 207, 148 | -28° |
| 1, 0.6, 16 | 187, 205, 176 | -9°, but nearly grey |
| 0.5, 1, 4 | 172, 190, 109 | -24° |
| **0.5, 1, 6, kept** | **157, 182, 109** | **-18°** |

Bright cyan could not be corrected with any setting. Green and blue inks together only make a dark teal.

## 5. Results

### 5.1 Question A: preview against the real panel

![Panel photo and preview](images/preview_vs_panel_photo.png)

The "as photographed" preview looks very close to the photo. This is **not independent proof**: the preview colours were measured on that same photo. It shows that the correction for uneven light works. A second photo, not used for the measurement, would be a real test.

### 5.2 Question B: old and current model

Each strip shows the picture, the first model, and the current model with Auto fit. Both results are drawn with the datasheet inks, as the eye would see the panel.

![demo](images/compare_demo.png)
![Red leaves](images/compare_mendhak-Red_Acer.png)
![Bluebells](images/compare_mendhak-Bluebells_Suspended_In_Time.png)
![Vor](images/compare_manuej-Vor.png)
![Flying boxes](images/compare_endycal-Flying_Boxes_Light.png)

| Picture | Version | Colour distance | Detail kept | Cost |
| --- | --- | --- | --- | --- |
| `demo` | First model | 0.133 | 70 % | 0.151 |
| | Current, Auto fit | **0.076** | 80 % | **0.088** |
| `mendhak-Red_Acer` | First model | 0.344 | 82 % | 0.207 |
| | Current, Auto fit | **0.195** | 63 % | **0.111** |
| `mendhak-Bluebells` | First model | 0.295 | 75 % | 0.193 |
| | Current, Auto fit | **0.157** | 88 % | **0.121** |
| `manuej-Vor` | First model | 0.351 | 82 % | 0.181 |
| | Current, Auto fit | **0.240** | 46 % | **0.139** |
| `endycal-Flying_Boxes` | First model | 0.221 | 100 % | 0.124 |
| | Current, Auto fit | **0.019** | 82 % | **0.024** |

How to read these numbers:

- They are **calculated** with the datasheet inks. If the real inks differ, the numbers change.
- The comparison covers palette, mixing and tone together. It does not say how much each change brings.
- Colours are closer on all five pictures, but three of them **keep less detail** than before. The first model spread every picture over the full range of the panel, which kept local contrast and made dark pictures far too light.
- Five pictures are a small sample, and four of them were also looked at while tuning.

### 5.3 Effect of shadow detail

Without Auto fit, with the other settings at their defaults:

| Picture | Shadow detail 0 | 0.5 | 1 |
| --- | --- | --- | --- |
| `demo` | 0.077, 80 % | 0.078, 79 % | 0.079, 78 % |
| `mendhak-Red_Acer` | 0.136, 53 % | 0.168, 57 % | 0.274, 44 % |
| `mendhak-Bluebells` | 0.108, 72 % | 0.142, 73 % | 0.213, 61 % |
| `manuej-Vor` | 0.204, 34 % | 0.224, 47 % | 0.306, 32 % |
| `endycal-Flying_Boxes` | 0.020, 82 % | 0.097, 52 % | 0.186, 57 % |

Each cell gives colour distance, then detail kept. A low value gives closer colours. For the three dark pictures, detail is best near the middle, which is why the default is 0.5.

## 6. Choices that are not measurements

These values were set by judgement on a few pictures. They are the first ones to question if a real result disappoints.

| Choice | Value | Where |
| --- | --- | --- |
| Weights for unreachable colours | 0.5 lightness, 1 chroma, 6 hue | `gamut.rs` |
| Chroma where those weights apply fully | 0.06 | `gamut.rs` |
| Blur of the eye | 1.5 pixels | `score.rs` |
| Size of local detail | 12 pixels | `score.rs` |
| Cost weights | 0.35 lightness, 1 colour, 2 detail | `score.rs` |
| Default shadow detail | 0.5 | `dither.rs` |
| Default sharpening | 0.35 | `prep.rs` |

## 7. Known limits and open questions

| Question | Why it matters | How to settle it |
| --- | --- | --- |
| Does a dithered picture look as predicted? | The whole model for question B is untested on the panel. | Send a dithered picture, photograph it, compare. |
| Are the datasheet inks those of this panel? | Dots are chosen from them. | Photograph the calibration chart in even light, with locked white balance. |
| Why is yellow more orange in the photo? | It is the largest disagreement left. | Same chart, ideally with a neutral grey card in the picture. |
| Is the real black lighter than L\* 17.6? | It sets the range for dark pictures. | Same chart. |
| Do dots blend exactly by area? | Light can spread sideways inside the panel and change the mix. This is not modelled. | Print patches of 25, 50 and 75 % dots next to solid inks. |
| Which reference light does the datasheet use? | The page does not say. The model treats its white as the monitor white. | Ask Waveshare. |
| How much does temperature change the inks? | The datasheet is given at 24 °C, and the panel works from 15 to 35 °C. | Photograph the chart at two temperatures. |

## 8. Reproduce the analysis

Measure the inks on the photo. Needs Python with Pillow:

```bash
python3 doc/tools/measure_inks.py doc/images/photo_samples.png
```

The sample positions belong to this photo. Another photo needs new positions in the script.

Compare the archived model with the current one, and rewrite the picture strips:

```bash
cd doc/tools/compare
B=/usr/share/backgrounds
cargo run --release -- ../../images ../../../screen_sw/assets/demo.png \
  $B/mendhak-Red_Acer.jpg $B/mendhak-Bluebells_Suspended_In_Time.jpg \
  $B/manuej-Vor.jpg $B/endycal-Flying_Boxes_Light.png
```

The test photographs are wallpapers installed with Ubuntu. The tool uses the current studio code, so its results change when the studio changes. Copy the new numbers into section 5 when that happens.

Write the calibration chart:

```bash
cd studio
cargo run --release -- chart calibration_800x480.ppm
```

| File | Content |
| --- | --- |
| [`tools/measure_inks.py`](tools/measure_inks.py) | Ink measurement on the panel photo |
| [`tools/compare/`](tools/compare/) | Comparison of the two models |
| [`archive/oklab_model/`](archive/oklab_model/) | First model, frozen for comparison. Do not edit. |
| [`images/`](images/) | Pictures of this document |

## 9. Log of changes

Add a line for each change of palette, model or weights, with its reason and the new numbers.

| Date | Change | Reason |
| --- | --- | --- |
| 2026-12-24 | Palette from the first photo, dithering in OKLab | First version |
| 2026-12-24 | Palette from the second photo | Less reflection |
| 2026-12-24 | Datasheet reflectances, mixing in linear light, hue protection, shadow detail, score, Auto fit | The panel reflects light, and the first model lost colours |
