#!/usr/bin/env bash

# Set up my-rice on a fresh Arch install. Safe to run again.
#
#   git clone <repo> ~/my-rice && ~/my-rice/install.sh

set -euo pipefail

RICE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
BACKUP="$HOME/.local/state/my-rice/backup-$(date +%Y%m%d-%H%M%S)"

THEME=""
PACKAGES=true APPS=false NVIDIA=false DRY_RUN=false LOGIN_ONLY=false

usage() {
  cat <<EOF
Usage: install.sh [options]

  --theme <name>   Theme to start with (default: the one saved in the repo)
  --apps           Also install the optional apps in packages/apps.txt
  --nvidia         Also install the NVIDIA driver (packages/nvidia.txt)
  --no-packages    Only link configs and set up services
  --login-theme    Only copy the current theme and wallpaper to the login screen
  --dry-run        Show what would happen without changing anything
EOF
}

while (($#)); do
  case "$1" in
  --theme)
    THEME="${2:?--theme needs a name}"
    shift
    ;;
  --apps) APPS=true ;;
  --nvidia) NVIDIA=true ;;
  --no-packages) PACKAGES=false ;;
  --login-theme) LOGIN_ONLY=true ;;
  --dry-run) DRY_RUN=true ;;
  -h | --help)
    usage
    exit 0
    ;;
  *)
    usage >&2
    exit 1
    ;;
  esac
  shift
done

step() { printf '\n==> %s\n' "$*"; }
die() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}
run() {
  if $DRY_RUN; then
    printf '   '
    printf ' %q' "$@"
    printf '\n'
  else
    "$@"
  fi
}

((EUID != 0)) || die "run this as your normal user; it asks for sudo when needed."
[[ "$RICE_DIR" == "$(realpath -m "$HOME/my-rice")" ]] ||
  die "the configs expect this repo at ~/my-rice, but it is at $RICE_DIR."
command -v pacman >/dev/null || die "this installer is for Arch Linux."

if [[ -z "$THEME" ]]; then
  THEME="$(cat "$RICE_DIR/generated/ACTIVE_THEME" 2>/dev/null || true)"
  THEME="${THEME:-rose-pine}"
fi
[[ -d "$RICE_DIR/themes/$THEME" ]] || die "no theme called '$THEME' in themes/."

read_list() { sed -E 's/#.*//; s/[[:space:]]+//g; /^$/d' "$RICE_DIR/packages/$1.txt"; }

# Link $2 to $1, moving anything already there into the backup folder.
link() {
  if [[ -e "$2" || -L "$2" ]]; then
    [[ "$(readlink "$2" || true)" == "$1" ]] && return
    run mkdir -p "$BACKUP$(dirname "$2")"
    run mv "$2" "$BACKUP$2"
  fi
  run mkdir -p "$(dirname "$2")"
  run ln -s "$1" "$2"
}

install_packages() {
  local packages
  mapfile -t packages < <(
    read_list core
    if $NVIDIA; then read_list nvidia; fi
    if $APPS; then read_list apps; fi
  )
  step "Installing ${#packages[@]} packages"
  run sudo pacman -Syu --needed "${packages[@]}"

  if ! command -v yay >/dev/null; then
    step "Installing yay (for AUR packages)"
    local build
    build="$(mktemp -d)"
    run git clone https://aur.archlinux.org/yay-bin.git "$build/yay-bin"
    run env -C "$build/yay-bin" makepkg -si
    rm -rf "$build"
  fi
  step "Installing AUR packages"
  mapfile -t packages < <(read_list aur)
  run yay -S --needed "${packages[@]}"
}

link_configs() {
  step "Generating theme: $THEME"
  run "$RICE_DIR/scripts/generate-theme" "$THEME"

  # The saved wallpaper is an absolute path that may not exist on this machine.
  local saved wallpaper
  saved="$(cat "$RICE_DIR/generated/ACTIVE_WALLPAPER" 2>/dev/null || true)"
  if [[ ! -f "$saved" || "$saved" != "$RICE_DIR/themes/$THEME/"* ]]; then
    wallpaper="$(find "$RICE_DIR/themes/$THEME/wallpaper" -type f \
      \( -iname '*.png' -o -iname '*.jpg' -o -iname '*.jpeg' \) | sort | sed -n 1p)"
    [[ -n "$wallpaper" ]] || die "no wallpaper found for '$THEME'."
    if $DRY_RUN; then
      echo "    set wallpaper: $wallpaper"
    else
      printf '%s\n' "$wallpaper" >"$RICE_DIR/generated/ACTIVE_WALLPAPER"
    fi
  fi

  step "Linking configs"
  local current="$RICE_DIR/generated/current"
  link "$current/hyprland.lua" "$CONFIG/hypr/hyprland.lua"
  link "$current/keybinds.lua" "$CONFIG/hypr/keybinds.lua"
  link "$RICE_DIR/config/hypr/monitors.lua" "$CONFIG/hypr/monitors.lua"
  link "$current/hyprpaper.conf" "$CONFIG/hypr/hyprpaper.conf"
  link "$current/config.jsonc" "$CONFIG/waybar/config.jsonc"
  link "$current/style.css" "$CONFIG/waybar/style.css"
  link "$current/theme.rasi" "$CONFIG/rofi/theme.rasi"
  link "$current/config" "$CONFIG/ghostty/config"
  link "$current/wezterm.lua" "$CONFIG/wezterm/wezterm.lua"
  link "$current/tmux.conf" "$CONFIG/tmux/tmux.conf"
  link "$current/nushell/config.nu" "$CONFIG/nushell/config.nu"
  link "$current/nushell/env.nu" "$CONFIG/nushell/env.nu"
  link "$RICE_DIR/scripts/rice" "$HOME/.local/bin/rice"

  # config.nu sources this file, so Nushell can't start without it.
  if [[ ! -s "$CONFIG/nushell/starship.nu" ]]; then
    if $DRY_RUN; then
      echo "    starship init nu > $CONFIG/nushell/starship.nu"
    else
      starship init nu >"$CONFIG/nushell/starship.nu"
    fi
  fi
  if [[ ! -e "$CONFIG/starship.toml" ]]; then
    link "$current/starship.toml" "$CONFIG/starship.toml"
  fi
}

install_login_theme() {
  step "Installing the login screen theme"
  local target=/usr/share/sddm/themes/my-rice wallpaper
  wallpaper="$(cat "$RICE_DIR/generated/ACTIVE_WALLPAPER" 2>/dev/null || true)"
  run sudo install -d "$target"
  run sudo install -m644 -t "$target" \
    "$RICE_DIR/config/sddm/Main.qml" \
    "$RICE_DIR/config/sddm/metadata.desktop" \
    "$RICE_DIR/generated/current/sddm/theme.conf"
  if [[ -f "$wallpaper" && ! "$wallpaper" =~ \.(mp4|webm)$ ]]; then
    run sudo install -m644 "$wallpaper" "$target/background"
  fi
}

setup_services() {
  step "Setting up one login manager: SDDM"
  local conf
  conf="$(mktemp)"
  printf '[General]\nDisplayServer=x11\n\n[Theme]\nCurrent=my-rice\n' >"$conf"
  # "zz" so it is read last and wins over any other file in this folder.
  run sudo install -Dm644 "$conf" /etc/sddm.conf.d/zz-my-rice.conf
  rm -f "$conf"

  # Two login managers at once is what caused the double login screen.
  local unit
  for unit in /etc/systemd/system/*.wants/ly@*.service /etc/systemd/system/*.wants/ly.service; do
    [[ -L "$unit" ]] && run sudo systemctl disable "$(basename "$unit")"
  done
  for unit in gdm lightdm greetd lxdm ly; do
    if systemctl is-enabled --quiet "$unit.service" 2>/dev/null; then
      run sudo systemctl disable "$unit.service"
    fi
  done

  # Takes effect at the next boot, so this can't end the current session.
  run sudo systemctl enable sddm.service NetworkManager.service bluetooth.service
}

if $LOGIN_ONLY; then
  install_login_theme
  exit 0
fi

if $PACKAGES; then install_packages; fi
link_configs
install_login_theme
setup_services

step "Building the Wi-Fi / Bluetooth / sound menu"
run cargo build --release --locked --manifest-path "$RICE_DIR/tools/rice-menu/Cargo.toml"

step "Done. Reboot to reach the new login screen."
if [[ -d "$BACKUP" ]]; then echo "Replaced files were moved to $BACKUP"; fi
