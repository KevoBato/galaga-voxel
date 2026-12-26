#!/bin/bash
# Starts Galaga Voxel from Batocera's Ports.
app="/userdata/system/add-ons/galaga-voxel/galaga-linux-x86_64.AppImage"
log="/userdata/system/logs/galaga-voxel.log"

# Batocera forgets anything saved outside /userdata.
export HOME="/userdata/system"
export XDG_DATA_HOME="${HOME}/.local/share"
export DISPLAY="${DISPLAY:-:0.0}"

# Full screen the first time. After that the game's own menu decides.
settings="${XDG_DATA_HOME}/galaga-voxel/galaga-settings.txt"
if [ ! -f "${settings}" ]; then
    mkdir -p "${settings%/*}"
    printf 'fullscreen = on\nview = voxel\n' > "${settings}"
fi

mkdir -p "${log%/*}"
echo "$(date): starting Galaga Voxel" > "${log}"
"${app}" "$@" >> "${log}" 2>&1
echo "$(date): closed (${?})" >> "${log}"
