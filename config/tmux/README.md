# tmux for multiple servers

Edit `tmux.conf.template`; theme generation renders it to
`generated/current/tmux.conf`. Your `~/.config/tmux/tmux.conf` already links
to that generated file. Do not load the template directly.

Start a session from your project directory:

```sh
cd /path/to/project
tmux new-session -s servers
```

Run your first server, then press **Ctrl+Space**, release both keys, and
press **|** to create a pane beside it. Run the second server there.
Use **Ctrl+Space**, then **-** for a pane below. Each pane has its own shell;
choose different ports when running multiple instances of the same server.

## Shortcuts

Each shortcut starts with Ctrl+Space, then the key below.

| Key | Action |
| --- | --- |
| `|` / `-` | Split beside / below, keeping the current directory |
| `h` / `j` / `k` / `l` | Move left / down / up / right |
| `H` / `J` / `K` / `L` | Resize; repeat quickly after the prefix |
| `z` | Zoom the current pane; press again to restore |
| `c` | New window in the current directory |
| `,` | Rename the current window, e.g. frontend or backend |
| `1`–`9` | Switch windows |
| `n` / `p` | Next / previous window |
| `w` | Choose a window |
| `v` | Read scrollback; use arrows or vi keys, `q` to leave |
| `d` | Detach while keeping servers running |
| `r` | Reload the generated configuration |

Click a pane to focus it; use the mouse wheel to scroll through output.

Reattach later:

```sh
tmux attach-session -t servers
```

List sessions with `tmux list-sessions`. Stop a server with Ctrl+C in its
pane. Type `exit` to close that shell. Detaching keeps processes running
while the computer stays on; it does not preserve them across a reboot.

If tmux is already running, apply the changes from a terminal:

```sh
tmux source-file ~/.config/tmux/tmux.conf
```

The larger history limit applies to newly created panes.
