mod-sources = Mod sources
installed-mods = Installed mods
sources-unavailable = The mod list is unavailable. You can play now and try again later.
sources-github-prompt = Paste a public GitHub repository link to add a source.
sources-empty = No mods listed.
sources-code-manual = Contains code. Install by hand.
all-categories = All categories
sources-all = All
sources-new = Not installed
sources-select-all = Select all
sources-install-marked = Install marked
update = Update
sources-failed-details = Failed   /   Select for details
sources-has-code = Contains code
sources-add = Add source
refresh = Refresh
sources-cycle = These mods need each other in a loop.
sources-installing = Installing mods
connecting = Connecting
downloading = Downloading
sources-unpacking = Unpacking and checking
sources-backing-up = Backing up
sources-cancel-keeps = Cancelling keeps the mods already installed.
stopping = Stopping…
sources-review = Review installation
sources-trust = Only install mods from authors you trust.
sources-confirm-play = Confirm and play
confirm = Confirm
sources-stopped = Installation stopped. Check Installed mods.
sources-install-play = { $count ->
    [one] Install and play   /   { $count } mod ({ $size })
    *[other] Install and play   /   { $count } mods ({ $size })
    }
sources-needed-by = Needed by { $name }
sources-local = a local folder or ZIP
sources-installed-version = Installed v{ $version } from { $from }
sources-conflict = Conflicts with { $name }.
sources-turn-off = Turn off { $name }
sources-min-game = Needs game { $version } or newer
sources-dependency = Needs { $name }{ $version }
sources-game-files = Uses files from { $game }
sources-authors-license = By { $authors }   /   { $license }
sources-needs-palmont = Needs Palmont on the map. Turn it on under Game files.
sources-feature = Needs the { $name } feature.
size-bytes = { $size } B
size-kib = { $size } KiB
size-mib = { $size } MiB
sources-count = { $shown } shown   /   { $marked } marked
sources-count-skipped = { $shown } shown   /   { $marked } marked   /   { $skipped } skipped
sources-install-count = { $count ->
    [one] Install { $count } mod ({ $size })
    *[other] Install { $count } mods ({ $size })
    }
sources-progress-index = Mod { $index } of { $count }
sources-progress-total = Overall progress   /   { $size } total
sources-review-count = { $count ->
    [one] { $count } mod   /   { $size }   /   { $repo }
    *[other] { $count } mods   /   { $size }   /   { $repo }
    }
sources-then-local = Then add { $name } v{ $version } from your local copy.
sources-backup = Replaces v{ $version } from { $from }. A backup will be kept.
sources-save-error = Could not save sources. { $error }
sources-saved-count = Saved ({ $count })
mod-needs = Needs { $name }
sources-entry-code = { $name } contains code.
sources-entry-dependency = { $name } needs { $id } { $version }.
sources-entry-conflict = { $name } conflicts with { $other }.
sources-unmark-parent = Needed by { $name }. Unmark it first.
sources-setup-game = Set up { $name } first.
sources-replace-id = Switches off { $id } v{ $version } from { $from }. Its files stay in place. The new copy keeps its on/off choice.
sources-installed-count = { $count ->
    [one] Installed { $installed } of { $count } mod.
    *[other] Installed { $installed } of { $count } mods.
    }
sources-failed-count = { $count } failed.
sources-cancelled-count = Cancelled with { $count } left.
sources-package-detail = { $error }
sources-repo-link = Use https://github.com/owner/repository
sources-repo-root = Use the repository link without a branch or file name
sources-required-missing = Could not find the required mods. Some sources are unavailable.
sources-versions-missing = No saved source offers all the required versions.
sources-error = { $error }
