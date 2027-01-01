#!/bin/sh
# Installs what SDL3 needs to be compiled, on Debian and Ubuntu.
set -eu
sudo apt-get update
sudo apt-get install --yes --no-install-recommends cmake pkg-config libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxfixes-dev libxi-dev libxss-dev libxtst-dev libxkbcommon-dev libwayland-dev wayland-protocols libdecor-0-dev libegl-dev libgl-dev libasound2-dev libpulse-dev libpipewire-0.3-dev libudev-dev libdbus-1-dev 
