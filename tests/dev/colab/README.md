# The shaders on a real NVIDIA card

A notebook for Google Colab. It draws the shaders in `seseragi` (the wallpapers, the bubbles and the
effects) on Colab's NVIDIA card, shows the pictures, and measures how long the card takes for each.

1. `tests/dev/colab/pack` puts `kazahana-shaders.zip` on your Desktop. It needs python3 and node. The zip contains only the
   compiled shaders and their test values.
2. Open `kazahana-shaders.ipynb` in Colab: File → Upload notebook.
3. Runtime → Change runtime type → T4 GPU → Save. Then Runtime → Run all, and choose the zip when it asks.

Colab's driver often lacks the OpenGL libraries. The notebook then looks for the matching ones and says what it does.
If OpenGL still does not run on the NVIDIA card, it stops and says so. It never falls back to the processor.

At the end there is one table, for 1920x1080 and for 3840x2160:

- **middle ms, worst ms:** the median and the longest of 200 frames, by the card's own timer.
- **60, 144, 240 Hz:** `yes` if even the worst frame was in time, `mostly` if the median was, `no` if not.
- **desktop**, the last line of each size, is everything in one frame: the living wallpaper, its small copy blurred
  in both directions, the island with an open panel, and the bubbles, in their real sizes and order.
- **notes:** if nothing is visible, if some pixels are NaN, or if the compiler warns. Its messages are below the table.

What the numbers are not:

- Each shader covers the whole screen, so that they can be compared. In use most are far smaller and
  cost less. Only the bubbles, the droplets and `desktop` have their real size.
- `desktop` is our shaders alone. Text, windows, and Minato's blur and shadows
  need part of the same frame time.
- `blur` is one of the two passes of a blur, over the whole screen. In use it is a small picture of 240 by 135.

The values are in `values.mjs`. A new shader needs a line there: `pack` stops and names what is missing. On a Mac,
`tests/dev/shader-cost` measures the same things.
