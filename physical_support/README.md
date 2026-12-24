# Building the e-ink picture frame

How to put the panel, the HAT and the Lyra Zero W inside the **Inspire Milo 13×18** frame: on its original back, or with 3D printed and wooden parts.

**Status: the frame is built and working** since 24 December 2026. It is the [simplest version](#simplest-reuse-the-original-back), on the original back, with [another fixing for the boards](#as-built). The rest of this page is the plan made before the build: its sizes marked as estimated come from photos, not from the finished frame.

**Before:** the projection made by Claude Opus from photos of the parts, before the build.

![Projection: the panel in the frame, made from photos of the parts](images/mockup_front.jpg)

**After:** the real frame, built and working.

![The finished frame, showing a picture](images/built_front.jpg)

## In short

- **It fits.** The panel glass (170.2 × 111.2 mm) goes in the 13×18 cm hollow of the frame, and the picture (160 × 96 mm) stays inside the visible opening.
- **The mat must be opened** from 140 × 90 to **159 × 95 mm**. It then hides the borders of the panel.
- **The depth is the difficulty.** The two stacked boards need about 6 mm more than the frame offers. With a 2 mm floor, the back sticks out by about **8 mm**.
- **Start with the simplest version:** [keep the original MDF back](#simplest-reuse-the-original-back), glue two wood strips on it, print nothing. The printed and wooden backs further down are for a closed, cleaner finish.

**Measure before printing.** The frame depth and the board spacing below were estimated from the photos. See [step 0](#step-0-measure).

## As built

![The back of the finished frame: boards, flat cable, adapter and USB-C cable](images/built_back.jpg)

*Some fixings and hanging parts are still missing, but the frame works well.*

The layout follows the plan: the boards at the top, the adapter over the notch, the USB-C cable leaving through the bottom. One thing changed:

- **Fixing of the boards:** plastic screws, glued on the MDF with **Araldite** (two-part epoxy), instead of wood strips and metal screws. Nothing is screwed into the MDF, so no screw can reach the panel behind it, and plastic cannot short the boards.

To do the same, put the screws in the holes of the board to space them (58 × 23 mm), glue them on the MDF, and let the epoxy harden fully before plugging or unplugging anything. Keep the glue off the boards.

## The parts

![The parts, with their sizes in mm](images/parts.jpg)

| Part | Size in mm | Source |
| --- | --- | --- |
| Frame, outside | 200 × 150 | Label |
| Frame, hollow at the back | about 181 × 131 | Label: takes 180 × 130 |
| Frame, visible opening | about 170.5 × 121.5 | Photo |
| Frame, total depth | **about 30, ± 4** | Photo, by perspective |
| Mat face to the back edge of the frame | **about 22.5, ± 3.5** | Photo, by perspective |
| Mat opening today | 140 × 90 | Label |
| Panel glass | 170.2 × 111.2 × 0.91 | Datasheet |
| Picture on the panel | 160 × 96, with 4.7 above, 10.5 below, 5.1 on each side | Datasheet |
| Orange cable of the panel | 24 long, 25.5 wide | Datasheet |
| Adapter | 45 × 21, holes 3 | Waveshare drawing |
| Flat cable | about 150 long | Photo |
| HAT | 65 × 30.5, holes 58 × 23 apart | Waveshare drawing |
| Zero W | 65 × 30, same holes | Luckfox drawing |

![The two boards stacked](images/stack.jpg)

The USB-C ports and the flat cable leave from the **same edge** of the stack. That edge goes down, so the power cable leaves through the bottom of the frame.

## Depth

![Section through the frame, from the bottom edge (left) to the top edge (right)](images/section.svg)

| Layer, from the glass to the wall | mm | Total |
| --- | --- | --- |
| Mat | 1.5 | 1.5 |
| Panel and thin foam tape | 1.4 | 2.9 |
| Carrier plate | 2.5 | 5.4 |
| Standoffs: room for the solder tails of the header | 4.0 | 9.4 |
| Zero W board | 1.2 | 10.6 |
| Space between the boards | 9.4 | 20.0 |
| HAT board | 1.6 | 21.6 |
| White 8-pin connector, not used but the highest point | 6.0 | 27.6 |
| Air | 0.5 | **28.1** |
| *Available in the frame* | | *22.5* |
| Back, 2 mm floor | 2.0 | 30.1 |

30.1 − 22.5 = 7.6, rounded to **8 mm** outside the frame. On a wall it reads as a thin shadow gap, and it leaves room for the cable.

## Layout

![Layout seen from the back](images/layout_back.svg)

- The panel sits 2.9 mm below the centre of the frame, so that the **picture** is centred.
- The orange cable goes around the bottom edge of the panel, through a notch in the carrier.
- The adapter lies on the back of the carrier, connectors towards you, held by foam tape.
- The flat cable is too long: it makes a loose Z above the adapter. Do not crease it.
- The plug goes in **PWR & OTG**, the port nearest to the corner. A cable tie takes the pull of the cable.

## Simplest: reuse the original back

The MDF board sold with the frame does the job of the printed carrier: it has the right size, and the clips of the frame already hold it. No 3D print, no screws in the frame.

![Layout on the original back, to scale](images/reuse_back.jpg)

Measured on the photo, within about 1.5 mm: the board lies **17 mm** below the back edge of the frame. With the panel and its tape it moves back to about 15.5 mm. The boards need about 22 mm, so the white connector of the HAT sticks out by **6 to 7 mm**. Four pads of 8 mm behind the corners of the frame hide that, and let the cable out.

### What to use

| Joint | Use | Do not use |
| --- | --- | --- |
| Panel on the MDF | 3 or 4 strips of thin double-sided tape, 0.5 mm | Liquid glue, super glue, hot glue: the panel could not be removed, and heat or uneven pressure can break it |
| Boards on the MDF, as built | Plastic screws glued with Araldite (epoxy) | Glue on the boards |
| Or: wood strips on the MDF | Wood glue | |
| Zero W on the strips | 4 small screws, 2.2 mm, **6 mm long at most** | Longer screws: they would reach the panel. Glue on the board |
| Adapter on the MDF | Foam tape, 1 mm | Hot glue near the connectors |
| Pads on the frame | Cork, felt or wood, 8 mm, glued | |

### Steps

1. Bend the four clips and take the board out. Remove the leg, its hinge and the hanger at the top centre, which is under the boards. The other hanger is out of the way and can stay.
2. The front of the board is flat, so the panel can lie directly on it. Check it again **after** removing the metal parts: slide a ruler over the front, and sand any burr or raised fibre. A bump under the glass can break the panel.
3. Print the [template](images/plan_reuse_back_A4.svg) at 100 % and tape it on the back of the board. Cut the notch, 30 × 9 mm, and sand its edges round for the orange cable.
4. Glue the plastic screws with Araldite, [as built](#as-built), and skip the screwing in step 5. Or glue two wood strips, 30 × 7 × 4 mm. If the solder tails of the Zero W are longer than 3 mm, make the strips thicker.
5. Separate the HAT from the Zero W. Screw the Zero W on the strips, USB-C ports towards the notch, then plug the HAT back.
6. [Open the mat](#step-1-open-the-mat) to 159 × 95 mm.
7. Tape the panel on the front, 6.5 mm above the bottom edge and centred in width. Around it, glue strips of card as thick as the panel with its tape, about 1.4 mm. They take the pressure of the clips instead of the glass.
8. Bring the orange cable through the notch, tape the adapter, connect the flat cable in a loose loop, and **test a full refresh**.
9. Put back the glass, the mat and the board. Close the clips gently. If they press hard, remove some thickness: never force them on the panel.
10. Glue the pads on the corners of the frame.

**On the wall:** two screws, about 100 mm apart, standing out by about 18 mm. The top bar of the frame rests on them, so the clips do not carry the weight. **On a desk:** use the [cradle](#scenario-c-desk-cradle), and adjust its slot to the frame with its pads. The original leg cannot stay: it crosses the place of the boards.

The boards stay open at the back. That is good for the heat; a sheet of card on the pads keeps the dust out.

![Template of the original back, scale 1:1](images/plan_reuse_back_A4.svg)

## See the model online

Nothing to install: these links open the 3D model in the [OpenSCAD Playground](https://github.com/openscad/openscad-playground), in the browser. Drag to turn it, scroll to zoom.

| | Exploded | Assembled |
| --- | --- | --- |
| Original back (simplest) | [open](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2E9NdIxIDojZnaEIpO614ikCbbT0qv633F7YkCIzX5f9ltNAYLEpl0NeAkTvoAMpjUWw/jheuWwYQ+dORnOlTyq9HVV13+qSlGJQaRway3B3FyCDPW9MpLPo+Aojc/Jpk+RkIWl9r2NC8EVKbvZzTAhD0DofI6ZsHPHDfaEONoEYbRlWDh4iI5rKZnE6uU/n2xvJzMBHc2mgLM+xSGViA6/SswdquRkegSpdJRSvTIa95wpgZyfdsd0Mb/h+wOWuJtvsauJsOQq+5Q0V/lUo4Td2AXJZNoeIuNNj7oKVd18ZckpXH8QDTwaq/+uf+wezt5s2zcoRRgBoAEAAA==) | [open](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPTU+EQAz9L/W6YZL1YORsPHs3htShLBNnKLYdkCX8dwc2Hozx1r6v9q0womBSqFdAb2GiF7QeanAUho+mKxxV6rGFEyhn8VSkr2tx/afKEgvRm41aOyc4V5dgfX7PSuJ5MBqs8pxc+jQLbGq561xcBK8k3MzNjBNpj0KN58hCbXPcUC9Eg0sYBjf2iwaPsdE8jizmyuU/n2xvJ5hQjmZToLk8pSGNkWA7QUdoWY4uRUZfe8ozS0I7P+3C6QK/4fsDtribb2krRFw42z4lbqnwKUcLu7ENxgJ1h1HppqeymuSy+azGKVx/kBJ4FC3+u+6xfTh72LZvWfeHYJcBAAA=) |
| Printed back | [open](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/DQAz9L2atelIZEJkRMztCkbk4zYm7ONi+hDbqf8dNxYAQm/2+7LfChIJFoVkBo6WZXtAGaCBQGj/a3jnaa8QOdqBcJZJLX1d3/aeqkp0YzCZtQhBc9sdkQ32vShJ5NBptH7mE8mmW2NRq34d8EjyTcLu0C86kAwq1kTMLde12Q6MQjaFgGsM0nDRFzK3WaWKx4Jf/fHJ528GMsjWbEy3+FH1NmTtybgc9oVXZ2rjQGc95ZilohyeX6nyE3/D9Blu+mm95K2Q8cbXrVDzX+VKzpauxS8YCTY9Z6aYnX02qb7GqcUnnH8QDt6ruv+sfu4dDhMvlG1Bg/I6ZAQAA) | [open, without the cover](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPTU+EQAz9L/W6YZL1YORsPHs3htShLBNnKHY6IEv47xY2Hozx1r6v9q0womDKUK+AXsNEL6g91OAoDB9NZxxV2WMLJ8hcxJNJX1dz/acqEo3oVcdcOyc4V5egfXkvmcTzoDRo5Tm59KkaWLOWrnNxEbyScDM3M06UexRqPEcWapvjRvZCNLiEYXBjv+TgMTa5jCOLOrv855Pt7QQTytFsCjTbUzzSANsJOkItcjQxEX3tGc8sCfX8ZLI8XeA3fH/AGnfzLWuFiAsX3afELRmfStSwG9ugLFB3GDPd9GSrSrHNl6ycwvUHscCjpvnvusf24exh274BGPx8HJUBAAA=) |
| Wooden back | [open](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPTU+EQAz9L+N1wyTrwcjZePZuDKlDWSbOUGw7IEv47xY2Hozx1r6v9q1uBIYsrl4dBI0TvoD2rnYe4/DRdMZhJQFad3JChQOa9HU113+qwsmIXnWU2nuGubpE7ct7EeRAg+KgVaDs86dqJBUtXefTwnBFpmZuZphQemBsAiVibJvjhgRGHHyGOPixXyQGSI2UcSRWb5f/fLK9ndwEfDSbIs721Exk+Ml1CFr4aGIi/Noznokz6PnJZDJd3G/4/oA17eZb1uoSLFR0nzK1aHwuSeNubKMSu7qDJHjTo63KxbZQRCnH6w9igUdN8991j+3DObht+wYmPrCAlQEAAA==) | |
| Desk cradle | | [open](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPTU/DMAz9L+Y6NdI4IHpGnLkjVJnUXaMlTWc7LVvV/47biQNC3Oz3Zb8FRmRMAvUC6DVM9IbaQw2OwnBuOuOoEo8tHEByYU8mfV/M9Z+qcDSiVx2ldo5xrk5B+/JZhNjnQWnQyufk0kU1ZBUtXefilfFGnJu5mXEi6ZGp8TlmprbZb4hnosElDIMb+6sEj7GRMo6Z1dnlP5+sHweYkPdmU6DZnmpJzrAeoCPUwnsTE9HXlvGaOaEeX0wm0wl+w487rHEz37MWiHjNRbcp5ZaMTyVq2Ixt0MxQdxiF7nqyVbnY5otoTuH2g1jgXtP8D91z+3T0sK7f9JP0fZUBAAA=) |

Single parts to print: [carrier plate](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2Y9NdIxIDojZnaEKpO614ikLrbT0qv630l7YkCILXmffiuMKJgU6hXQW5joBa2HGhyF4aPpCkeVemzhBMpZPBXp61pc/6myxEL0ZqPWzgnO1SVYn9+zkngejAarPCeXPs0Cm1ruOhcXwSsJN3Mz40Tao1DjObJQ2xwd6oVocAnD4MZ+0eAxNprHkcVcaf5zyfZ2ggnlWDYFmstRHkUCCWwn6AgtyzGm6Ohrj3lmSWjnp6LU6QK/4fsDtribb3ErRFw42/5K3FLhU44WdmMbjAXqDqPSTV9qa5Ncfj6rcQrXH6QEHkuL/657bB/OHrbtG9cq9EyYAQAA), [cover](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2Y9NdIxIDojZnaEKpO614ikLrbT0qv630l7YkCILXmffiuMKJgU6hXQW5joBa2HGhyF4aPpCkeVemzhBMpZPBXp61pc/6myxEL0ZqPWzgnO1SVYn9+zkngejAarPCeXPs0Cm1ruOhcXwSsJN3Mz40Tao1DjObJQ2xwd6oVocAnD4MZ+0eAxNprHkcVcaf5zyfZ2ggnlWDYFmstRnicS2E7QEVqWY0pR0dce8syS0M5PRafTBX7D9wdscTffwlaIuHC2/ZW4pcKnHC3sxjYYC9QdRqWbvtTWJrn8fFbjFK4/SAk8dhb/XffYPpw9bNs3AwQRdZYBAAA=).

[![Original back, exploded](images/simple_exploded.png)](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2E9NdIxIDojZnaEIpO614ikCbbT0qv633F7YkCIzX5f9ltNAYLEpl0NeAkTvoAMpjUWw/jheuWwYQ+dORnOlTyq9HVV13+qSlGJQaRway3B3FyCDPW9MpLPo+Aojc/Jpk+RkIWl9r2NC8EVKbvZzTAhD0DofI6ZsHPHDfaEONoEYbRlWDh4iI5rKZnE6uU/n2xvJzMBHc2mgLM+xSGViA6/SswdquRkegSpdJRSvTIa95wpgZyfdsd0Mb/h+wOWuJtvsauJsOQq+5Q0V/lUo4Td2AXJZNoeIuNNj7oKVd18ZckpXH8QDTwaq/+uf+wezt5s2zcoRRgBoAEAAA==)

- The first display takes up to a minute: the browser downloads OpenSCAD, then computes the model.
- The **view** menu on the right gives the other views and parts. Changing a measure below it updates the model, only in your browser. On a phone, the menu is under **Customize**.
- The links read [`cad/eink_frame.scad`](cad/eink_frame.scad) from the `main` branch on GitHub.

## CAD drawings

Eight A3 sheets with dimensions and sections, all in one file: [`cad/drawings/eink_frame_drawings.pdf`](cad/drawings/eink_frame_drawings.pdf). Each sheet also exists as DXF, for FreeCAD, LibreCAD, QCAD or Fusion.

| Sheet | Part | Scenario |
| --- | --- | --- |
| [1](cad/drawings/1_assembly.dxf) | Assembly, section and parts list | A |
| [2](cad/drawings/2_carrier_plate.dxf) | Carrier plate | A, B |
| [3](cad/drawings/3_carrier_rim_spacer.dxf) | Carrier rim and spacer | A, B |
| [4](cad/drawings/4_cover.dxf) | Printed cover | A |
| [5](cad/drawings/5_mat.dxf) | Mat, new opening | A, B |
| [6](cad/drawings/6_wood_ring.dxf) | Wooden ring | B |
| [7](cad/drawings/7_wood_back.dxf) | Wooden back and blocks | B |
| [8](cad/drawings/8_cradle.dxf) | Desk cradle | C |

![Sheet 1: assembly](cad/drawings/1_assembly.png)
![Sheet 4: cover](cad/drawings/4_cover.png)

The sheets are made from the 3D model. After changing the measures of [step 0](#step-0-measure), make them again:

```bash
cd cad
python3 -m venv .venv && .venv/bin/pip install ezdxf matplotlib shapely
.venv/bin/python drawings.py
```

## Scenarios

| | A. Printed back | B. Wooden back | C. Desk cradle | D. Flush back |
| --- | --- | --- | --- | --- |
| Use | Wall | Wall | Table | Wall, very flat |
| New parts | Carrier, cover, 4 spacers | Carrier, 4 spacers, wood | A or B, plus 2 wooden sides | Carrier, a thin back, 8 wires |
| Outside the frame | 8 mm | 9 mm | 8 or 9 mm | 0 to 2 mm |
| Look from the side | Plastic edge | Wood on wood | Wood stand | Frame only |
| Difficulty | Low | Medium | Low once A or B is done | High |
| Verdict | Closed back, for a 3D printer | Best finish | Best on a desk | Only if the measured depth allows it |

### Scenario A: printed back

![Exploded view of the printed version](images/exploded.png)

From the front to the back: frame, glass, mat, panel, **carrier** (green), boards, **cover** (blue).

- The carrier has a pocket for the panel. It is printed as a plate and a rim, glued together. The rim touches the mat, so the pressure goes to the rim and not to the panel.
- The cover has four posts that hold the carrier in place. Eight screws go into the frame.
- Keyholes allow hanging in landscape and in portrait. In portrait the cable leaves on the side.

![The open back with the electronics in place](images/open.png)
![The closed back](images/wall.png)

### Scenario B: wooden back

![Wooden back: ring and plywood](images/wood.png)

The same printed carrier, closed by a **wooden ring** 6 mm thick and a **plywood back** 3 mm thick. Oak strips, or strips stained like the frame, make the added depth look like part of it.

| Piece | Quantity | Size in mm |
| --- | --- | --- |
| Long strip | 2 | 200 × 12 × 6 |
| Short strip | 2 | 126 × 12 × 6 |
| Back, plywood | 1 | 200 × 150 × 3 |
| Block, glued under the back | 4 | 8 × 8 × 22.6 |

The lower long strip gets a slot 6 mm wide for the cable, 60 mm from the centre. Full-size plan, to print at 100 % and glue on the wood: [`images/plan_wood_back_A4.svg`](images/plan_wood_back_A4.svg).

![Plan of the wooden back](images/plan_wood_back_A4.svg)

### Scenario C: desk cradle

![The frame on its desk cradle](images/desk.png)

The frame of scenario A or B rests in two sides cut in 12 mm plywood, joined by two 8 mm dowels. It leans back by 15°. Nothing is fixed to the frame, so it can go back on the wall.

Feet screwed on the back were ruled out: the glass is at the front, so the frame would tip forward.

Full-size plan: [`images/plan_wood_cradle_A4.svg`](images/plan_wood_cradle_A4.svg). The sides can also be printed.

![Plan of the cradle sides](images/plan_wood_cradle_A4.svg)

### Scenario D: flush back

Separate the boards, put them side by side and join them with the 8-wire cable, following the [connection table](../README.md#connection). The HAT alone still needs about 24 mm with its header and its connector, for 22.5 mm available. Removing the glass of the frame gains 2 mm.

The gain is small and the wiring is more fragile. This version is not drawn in the CAD file.

## Building scenario A

### Step 0: measure

Take the frame apart and measure with a caliper. Write the values at the top of [`cad/eink_frame.scad`](cad/eink_frame.scad): everything else follows.

| Measure | Name in the file | Value used |
| --- | --- | --- |
| Back of the glass to the back edge of the frame | `depth_behind` | 22.5 |
| Hollow, long side and short side | `rebate_w`, `rebate_h` | 181, 131 |
| Thickness of the mat | `mat_t` | 1.5 |
| Free space between the two boards | `board_gap` | 9.4 |
| White 8-pin connector, height over the HAT | `hat_connector` | 6.0 |
| Solder tails under the Zero W | `pin_tails` | 4.0 |

Also check that the hollow has the same width down to the back edge, and that its walls are at least 8 mm thick where the screws go. The photo of the back suggests a hollow of about 183 × 133 mm and walls of about 8.5 mm. The four clips must be bent away or pulled out.

### Step 1: open the mat

![Where to cut the mat](images/mat.svg)

Cut from the back with a sharp blade and a metal ruler, in several light passes. Try the opening on a sheet of paper first, over the panel. A printed or a new mat works too if the cut goes wrong.

### Step 2: print

Export the files after changing the measures:

```bash
cad/render.sh parts     # STL for the printer, DXF for the wood, in cad/out/
```

| Part | Quantity | Size in mm | Position |
| --- | --- | --- | --- |
| `carrier.stl` | 1 | 180.2 × 130.2 × 7.5 | Plate down, standoffs up, no support |
| `carrier_rim.stl` | 1 | 180.2 × 130.2 × 1.4 | Flat. Glue it on the smooth side of the plate. Card 1.4 mm thick works too |
| `cover.stl` | 1 | 198 × 148 × 24.6 with the posts | Flat side down, no support |
| `spacer.stl` | 4 in one file | Ø 5.5 × 9.4 | Standing |

The cover needs a bed of at least 200 × 150 mm. PLA is enough indoors, away from the sun. Print the thin rim first: it is quick, and it checks the fit in the hollow and around the panel.

### Step 3: buy or find

- 4 screws M2.5 × 16, for the boards. They cut their thread in the carrier.
- 8 countersunk wood screws 3 × 16 for the printed cover, or 3 × 20 for the wooden back.
- Double-sided foam tape, 0.5 mm for the panel and 1 mm for the adapter.
- A USB-C cable with a short plug. An angled plug makes the bend easier.
- One small cable tie, and two wall screws with a head under 8 mm.

### Step 4: assemble

1. Put a test picture on the panel, then **unplug the power**.
2. Screw the boards on the **empty** carrier: Zero W, four spacers, HAT, with the USB-C ports towards the notch. Tighten by hand. Doing it before the panel is in place keeps the force away from the glass.
3. Lay the panel face down on a soft cloth. Put three small strips of 0.5 mm tape on its back, not on the orange cable.
4. Put the carrier on the panel, with the notch over the orange cable.
5. Bring the orange cable around the edge once, without a sharp fold, and stick the adapter with foam tape.
6. Connect the flat cable, contacts on the same side as today, and lay it in a loose Z.
7. **Test now:** power, Wi-Fi, one full refresh. The rest hides everything.
8. Clean the glass. Lay the frame face down, then glass, mat, and the carrier with the panel. Check from the front that the picture is centred in the mat.
9. Plug the USB-C cable, fix it with the cable tie, and lead it to the slot.
10. Close the cover. Drill 2 mm pilot holes: MDF splits easily. If the cover does not touch the frame, **do not force it**: measure again.

## Points to watch

| Risk | What to do |
| --- | --- |
| Pressure on the panel | Pressure must go through the rim of the carrier. The panel must not bend when the cover is closed |
| Fold of the orange cable | One fold, towards the back, away from the edge of the glass. The datasheet gives a radius over 0.5 mm |
| Wi-Fi behind the panel | The panel contains metal. Test the signal with the back closed. The board can use the onboard antenna (GPIO 55 high) or an external one, see the [main README](../README.md#software) |
| Heat | The panel works between 15 and 35 °C. The slots of the back are over the boards. Check the temperature after some hours, and do not hang the frame over a radiator |
| Reflections | The glass of the frame protects the panel, but it reflects. It can be left out: the panel is then exposed, and `depth_behind` grows by 2 mm |
| Reset and flashing | RESET and BOOT are inside. Open the back to flash with BOOT |

## Files

```text
cad/eink_frame.scad   the model: measures at the top, all parts and views
cad/render.sh         exports the parts to cad/out/, and the 3D views of this page
cad/viewer_links.py   prints the links that open the model online
cad/drawings.py       makes the dimensioned sheets from the model
cad/drawings/         the sheets: one PDF, and a DXF and a PNG for each
images/               drawings, views and photos of this page
```

The parts, the 3D views and the sheets in `cad/drawings/` follow the model. The SVG drawings in `images/`, including the two A4 plans, keep the values of the table in step 0: after a change, use the sheets instead.
