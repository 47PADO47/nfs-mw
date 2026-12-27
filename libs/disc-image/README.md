# disc-image

Read files from a player's own disc image using a bounded, seekable stream per file.
`Image::open` reads ISO 9660 and Joliet. `Image::open_xbox` reads an Xbox 360 game partition
(XDVDFS) in a full XGD2 image or on its own. Neither method mounts an image or runs code from it.
The caller selects the format, verifies the edition and decides which files to read.
