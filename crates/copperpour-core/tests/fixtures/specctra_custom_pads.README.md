# Specctra fixture with custom-shape pads (#1465)

`specctra_custom_pads.kicad_pcb` is `specctra_two_resistors.kicad_pcb` with two of
KiCad's stock footprints whose pads include `smd custom` ones. It was made and
saved by KiCad 10.0.8's `pcbnew` API with `specctra_custom_pads.generate.py`,
then re-saved with `kicad-cli pcb upgrade --force`:

| Reference | Footprint | Position | Rotation | Nets |
|---|---|---|---|---|
| `MIC1` | `Sensor_Audio:InvenSense_ICS-43434-6_3.5x2.65mm` | (95, 40) mm | 90° | pad 1 `VCC`, pad 3 `GND` |
| `U1` | `Package_DFN_QFN:VQFN-20-1EP_3x3mm_P0.45mm_EP1.55x1.55mm` | (115, 40) mm | 0° | pad 1 `VCC`, pad 5 `GND` |

`MIC1`'s pad 3 is the ground ring around a bottom-port microphone's sound hole,
which is a non-plated hole: a 0.3 mm circle anchor and one unfilled `gr_circle`
primitive with a 0.3 mm stroke, turned 90° in the footprint. `U1`'s eight corner
pads are custom polygons with one anchor size and different shapes.

To regenerate on Linux (on macOS, set `KICAD_FOOTPRINT_DIR` and `KICAD_CLI` as
the script's docstring says):

```text
python3 specctra_custom_pads.generate.py
```

## Oracle

`specctra_custom_pads.native-kicad-10.dsn` was exported from the saved board by
KiCad 10.0.8's `pcbnew.ExportSpecctraDSN(board, path)`. Only the absolute output
path in the root `(pcb ...)` identifier was normalized to `board.dsn`.

KiCad writes each custom pad as one `polygon` on `F.Cu`, the outer outline of the
pad's merged copper, under a padstack named after that shape. `MIC1`'s ring is
written as the filled disc of its outer edge
(`Cust[T]Pad_300.000000x300.000000_1625.002000x1625.002000_35_um_...`), and the
eight `U1` corner pads get eight padstacks, although their anchors are the same.
