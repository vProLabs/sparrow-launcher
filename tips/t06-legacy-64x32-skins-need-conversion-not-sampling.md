# t06 - A 64x32 skin must be converted, not sampled

- **Confidence:** MEASURED (unit tests plus a rendered preview in this repo).
- **Context:** `src/ui/widgets/skin3d.rs`, `src/services/skins/mod.rs`.

What we believed: accepting 64x32 in the PNG decoder was enough, because the
renderer scaled by `h/64` and clamped samples into the image.

What actually happened: `SkinTex::sample` computed `sy = h/64 = 0` and then
clamped every `v >= 32` to row 31. Legacy skins keep the right leg, body and
right arm in rows 16..32, while the modern left arm and left leg live at
`v = 48..64`. Every sample below the body read row 31, so the left limbs
repeated the bottom row of the right limbs and lower faces smeared. A
vertical-gradient leg test that should show rows 2, 5 and 9 as different colors
showed the same color at all three.

Fix: convert the whole 64x32 atlas to 64x64 once, before sampling. Copy the
head `(0,0)-(32,16)` and rows `(0,16)-(56,32)` verbatim, then rebuild the left
limbs with skinview-utils' **per-face horizontal mirror** (not one mirror of
the whole 4x12 block):

    right leg -> left leg dst:
      top (4,16)->(20,48)      bottom (8,16)->(24,48)
      outer (0,20)->(24,52)    front (4,20)->(20,52)
      inner (8,20)->(16,52)    back (12,20)->(28,52)
    right arm -> left arm dst:
      top (44,16)->(36,48)     bottom (48,16)->(40,48)
      outer (40,20)->(40,52)   front (44,20)->(36,52)
      inner (48,20)->(32,52)   back (52,20)->(44,52)

Leave modern-only regions transparent and preserve alpha. The renderer also
converts a direct 64x32 argument, so a caller cannot bypass the decoder.

Evidence: `convert_legacy_skin_64x32` tests in `src/services/skins/mod.rs`
assert every destination face tag and alpha 77 on a head pixel. The render test
`legacy_64x32_renders_left_limbs_without_row_smear` checks leg rows 2, 5 and 9
plus the arm on screen. A synthetic legacy preview (scratch, not committed)
showed both legs with mirrored per-face gradients and no row smear.
