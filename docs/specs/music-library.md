# Music folders and linked songs

This extends [custom music](custom-music.md) and [the jukebox](eatrax-jukebox.md) section 12.
It supersedes the older limits on showing custom tracks and refreshing folders.

## Using EA Trax

1. Under **Options → Audio**, choose **Open Music Folder** and put files directly in that
   folder. **Link Music Folder** also lets you browse to another folder with the arrow keys
   or D-pad. Open a directory with Right and select **Use This Folder** to link it. Back cancels.
2. Open **Options → EA Trax**. The first row filters songs by source when additional music is
   available. Move Left or Right to pick a source. The next row turns that whole group off
   with Left or enables it in both contexts with Right.
3. On a song, use Left and Right for **Off**, **Menu**, **Racing** or **All**. Racing includes free
   roam. Preview works even for disabled songs. On an imported song, the Source shortcut
   returns to the filter. Reopen EA Trax after adding files.
4. Linking Palmont also enables the Carbon songs. **Unlink Music Folder** only removes the
   extra folder link. The profile folder and linked game remain available.

The default location is `Music` next to the profile's `config.toml`. The separate
`music_library.toml` holds the additional folder link and song modes.

## The player's library [design]

* Audio options open the profile's Music folder and let the player choose an additional
  folder or forget its link. No music is moved. Scan the same extensions as the radio.
  Keep explicit playlists, captions, context overrides and mods. Read tags on a worker at
  startup and on entering EA Trax. Publish a complete snapshot to both the radio and the menu.
* Without additions use the existing screen. Otherwise put a source filter above the list.
  Show all songs together or choose Most Wanted, Carbon, My Music or Mods. A filtered list
  provides a group switch. Keep the four installed mode labels, Preview, play order and
  the original table's Grab. Give large lists a quick route back to the filter.
* In Custom, the mixed list has separate song, source and mode columns. A filtered list
  gives the source column back to the song. Keep one song text size. Shorten long names
  with an ellipsis and scroll the selected name after a pause. With reduced motion, show
  the full selection beside the list instead. Keep the original package's row layout.
* The original file still holds just the original table. Store additional choices by file
  identity or linked event in a separate profile file. Missing entries retain their choices.
  Never make the order of directory enumeration an ID.
* Menu and Racing use the existing front-end and driving lists, including ordinary races.
  Keep the existing prologue and interactive music gates. Additions mix with the original
  list unless the player already uses replacement. Keep the shared history and HUD card.
* Probe files and read install metadata off the game thread. Stream on demand through bounded
  queues. Reduce loud imports toward the measured radio level without boosting silence.
  Skip unavailable tracks and allow a rescan to recover.

## Carbon PC [verified from install data]

Use the same install resolver as Palmont. Of the four CB_MUS maps under SOUND/PFDATA,
only project 0 has start events matching music collections in GLOBAL/ATTRIBUTES.BIN.
Match PathEvent by its low 24 bits. Artist, SongName and Album are modern StringKey fields
at layout offsets 0, 8 and 16. The event is at 32. The 30 matching events each lead to
one full-length stream. Event order and stream order differ. Check the map and stream file
pair and admit only titled, matched songs. Read directly from the install.

Projects 1 and 2 have 383 and 327 short streams with partnode and newnode variables.
Project 3 has 991 streams and crew and canyon race variables. These appear to be interactive
scores [inferred]. The assignment of the first two to particular gameplay states is unknown.
None of these, nor other unmatched material in project 0, belongs in the list.

Source: inspection of the local PC map headers, stream tables, event targets and attribute
records. No executable analysis or external track list.
