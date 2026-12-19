# my-rice

Hyprland desktop for Arch Linux: one theme across the login screen, lock
screen, bar, launcher, notifications, terminals, tmux and Nushell.

## Install on a fresh Arch system

Do a minimal Arch install with a normal user that can use `sudo`, log in on
the text console, then:

```bash
sudo pacman -S --needed git
git clone https://github.com/Ankit-69k/master-dotfiles.git ~/my-rice
~/my-rice/install.sh --nvidia --apps
reboot
```

Leave out `--nvidia` on machines without an NVIDIA card, and `--apps` to skip
the optional apps. If the repo is private, sign in first (`github-cli`).
Use `install.sh --dry-run` to see every step without changing anything.

The repo has to live at `~/my-rice`. Existing configs are moved to
`~/.local/state/my-rice/`, not deleted, and running it again is safe.

## Everyday use

| Keys | Action |
|---|---|
| SUPER+L | Lock the screen (also after 3 min idle, and before sleep) |
| SUPER+SHIFT+T | Change theme |
| SUPER+SHIFT+P | Change wallpaper |
| SUPER+M | Monitor setup |

The lock screen follows the theme by itself. The login screen lives in a
system folder, so update it with `~/my-rice/install.sh --login-theme`.

## Layout

- `packages/`: what gets installed (`core`, `aur`, `apps`, `nvidia`)
- `config/`: config templates; edit these, not `generated/`
- `themes/`: colors and wallpapers
- `scripts/`: theme, wallpaper, lock and menu commands
