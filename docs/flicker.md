# Finding flicker

The native renderer can record a burst of consecutive SDR frames just before presentation. This includes
temporal effects and UI. A screenshot redraw changes the ray budget and history. Readback stalls the GPU,
so use this for image analysis only. Disable frame generation. This does not capture monitor processing.

Build the game with the optional `flicker` feature. Set `BLACKBOX_FRAME_DIR` to an existing empty directory
outside the checkout. The command `flicker street 32` starts a burst in a **new** subdirectory named
`street`. Use a simple name and 3 to 240 frames. Each file is a lossless RGB PPM, about 6 MB at 1080p.
Use one native renderer, an offscreen output or a readable swapchain, and a private copy of the profile.
The feature is off by default. Ordinary builds have no capture hook.

## Still and slowly moving views

Use Python 3 with numpy and opencv-python. Run from the checkout. For a world view, copy a pose
from the camera status line. This example prints one console command per line.

```sh
python tools/flicker.py street --script 2617 -296 50 180 -4 60 --hour 12
```

Pass each printed line as a separate `--exec` argument to `view-world` at that location. Set
`NFSMW_LAB_FRAME_SECONDS=0.016666667` in the game process. The script holds the camera and hour,
turns off traffic, selects an untreated picture and lets the view settle. Use matching weather and
settings. The first frames after a cut may still be loading. For a menu, use
`console flicker board 32` in a UI script after settling, then `wait 1` before leaving.
Check the game log for capture errors. An incomplete burst is rejected.

For a slow move, add `--step 0.01 0 0` to the script generator. Each step moves the free camera in
world metres without the camera cut a new absolute pose would cause. Keep steps below 10 cm.
For a longer test add `--count 60`. After the run, analyse the burst directory.

```sh
python tools/flicker.py /path/to/frames/street
python tools/flicker.py /path/to/frames/pan --motion
```

## Reading the results

The default block is 16 × 16 pixels. At least 3% of its tracked pixels (minimum two) must change
by at least 6 luma levels out of 255 for an active step. Adjust `--block`, `--fraction` and
`--threshold` together if needed.

* A return is an excursion of one to five frames. The same pixels must stay above the threshold on the
  same side of their initial value and then come back within half the threshold. Counted once per
  starting frame and block. Different blocks can see the same flash.
* Shimmer means at least a quarter of adjacent pairs are active, with a minimum of three pairs.
  A block can qualify for both. The score is RMS luma change across all tracked pixels and steps,
  setting below-threshold differences and inactive steps to zero. Larger and more frequent changes rank higher.
* The `flicker` folder contains `report.json` and before, during and after crops for the top eight blocks.
  The outline marks the block. Coordinates are zero-based from the top left. For shimmer without a return
  the triplet shows the strongest step. The log counts reused scene images. An entirely reused scene
  cannot establish whether freshly rendered light would be stable.
* Still analysis checks the view-projection matrices. Motion mode uses OpenCV DIS flow to the middle
  frame, rejects inconsistent forward and backward tracks and smooths luma at 1.25 pixels for measurement.
  Its crops are aligned grayscale, with invalid pixels black. Check coverage. Occlusion, resampling,
  animated lights, text, water and moving objects can all score highly. Inspect the crops and compare
  matching runs with the effect switched off before drawing conclusions. A moving score is an estimate.
