Milwhy Launcher - mascot resources
===================================
Season sets are taken from the four supplied seasonal packs:
  seasons/winter  <- milwhario_fox_mascot_christmas_72_animations.zip
  seasons/spring  <- milwhario_fox_mascot_72_animations.zip
  seasons/summer  <- milwhario_fox_mascot_summer_72_animations.zip
  seasons/autumn  <- milwhario_fox_mascot_autumn_72_animations.zip

Only the clips used by the calm behaviour controller are embedded:
  idle, idle-blink, sit-idle, sleep-deep, walk-left, walk-right,
  wave, happy, surprised

Original README.txt and manifest.json of each pack are kept next to the GIFs.
All GIFs are embedded into the binary at compile time (src/mascot/assets_list.rs);
there is no runtime dependency on ZIP archives or absolute paths.

Rebuilt animation frames for all seasons
----------------------------------------------------
The pre-rendered GIFs had detached accessory fragments and headwear drift in
the three dressed seasons. All nine embedded clips in each of the four
seasonal sets were rebuilt from the clean full-canvas pose PNGs in the supplied
packs. Spring uses its own shorter frame map and remains without headwear. The
original ZIP archives are not modified.

  - every frame uses the matching clean pose; the second walking pose receives
    its season-specific hat and clothing pixels shifted with the moving head
    and torso, instead of leaving them behind at step-A coordinates;
  - stale detached sprite parts are removed from the old GIF frame;
  - small ambient particles from the original GIF (stars, snowflakes, leaves,
    hearts, plus signs) are copied back outside the character silhouette;
  - broad components around the head/torso and large fragments are dropped;
  - frame delays, 256x256 canvas, transparent background and looping are kept.

The reproducible script is tools/fix_mascot_headwear.py with the cached
alignment table tools/headwear_align.json. Runtime does not need Python, the
ZIP packs or the pose PNGs.
