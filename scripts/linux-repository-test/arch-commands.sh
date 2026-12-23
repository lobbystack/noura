# shellcheck shell=bash
# The commands from the website's quickstart. Keep both the same.
curl -fsSL https://noura.app/linux/arch/noura.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key hello@noura.app
printf '\n[noura]\nSigLevel = Required\nServer = https://noura.app/linux/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu noura
