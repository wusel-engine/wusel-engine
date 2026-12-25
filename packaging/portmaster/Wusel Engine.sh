#!/bin/bash
# Wusel Engine for PortMaster handhelds (experimental).
XDG_DATA_HOME=${XDG_DATA_HOME:-$HOME/.local/share}
if [ -d "/opt/system/Tools/PortMaster/" ]; then
  controlfolder="/opt/system/Tools/PortMaster"
elif [ -d "/opt/tools/PortMaster/" ]; then
  controlfolder="/opt/tools/PortMaster"
elif [ -d "$XDG_DATA_HOME/PortMaster/" ]; then
  controlfolder="$XDG_DATA_HOME/PortMaster"
else
  controlfolder="/roms/ports/PortMaster"
fi
source "$controlfolder/control.txt"
[ -f "${controlfolder}/mod_${CFW_NAME}.txt" ] && source "${controlfolder}/mod_${CFW_NAME}.txt"
get_controls

GAMEDIR="/$directory/ports/wuselengine"
cd "$GAMEDIR" || exit 1
> "$GAMEDIR/log.txt" && exec > >(tee "$GAMEDIR/log.txt") 2>&1

# the player's games go into gamedata/, a folder for each (see README.md)
export WUSEL_PORTMASTER=1
export WUSEL_HOME="$GAMEDIR/conf"
export WUSEL_DATA="$GAMEDIR/gamedata"
mkdir -p "$WUSEL_HOME"

pm_platform_helper "$GAMEDIR/wusel-engine"
./wusel-engine --fullscreen
pm_finish
