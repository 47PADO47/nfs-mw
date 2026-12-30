mod-cannot-load = Cannot load this mod
mod-turn-on = Turn it on
mod-turn-off = Turn it off
mod-install-dependency = Install it
mod-find-source = Find in sources
mod-needs-version = Needs a different version of { $name }
mod-works-with = Works with { $name }
mod-needs-loaded = Needs { $name } to load
mod-conflicts = Conflicts with { $name }
reject-manifest = { $error }
reject-no-manifest = the folder has no mod.toml
reject-not-allowed = not in mods.allowed
reject-duplicate = duplicate id; version { $version } is kept
reject-game = the mod supports other games, not { $game }
reject-version = needs game version { $min } or newer (this build is { $current })
reject-abi = the mod is built for ABI { $required }, this host speaks { $host }
reject-interface = required interface { $id } is not offered
reject-interface-version = required interface { $id } is offered as { $offered }, the mod needs { $required }
reject-install = needs { $name }: say where it is installed
reject-install-unknown = needs the game { $id }, which this version does not know
reject-feature-off = needs { $name }, which is off
reject-feature-unknown = needs { $id }, which this version does not have
reject-conflict = does not run beside { $id } { $version }
reject-dependency = dependency { $id } is missing
reject-dependency-version = dependency { $id } is version { $found }, the mod needs { $required }
reject-dependency-rejected = dependency { $id } was rejected
reject-cycle = dependency cycle: { $members }
reject-library = library { $file } is not in the folder
reject-load = { $error }
shared-car-parts = the car parts list
shared-car-settings = car settings
shared-with-mods = { $count ->
    [one] Shares { $name } with { $count } other mod
    *[other] Shares { $name } with { $count } other mods
    }
need-game-version = Game { $min } or newer (this build { $current })
need-game-files = { $required ->
    [yes] The files of { $name }
   *[no] The files of { $name }, if you have it
    }: { $state ->
    [found] found
   *[missing] not found
    }.
need-palmont = Palmont on the map
need-feature-state = { $name }: { $state ->
    [on] on
   *[off] off, or not in this version
    }.
