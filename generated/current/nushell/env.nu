# AUTO-GENERATED — theme: tokyo-night

$env.EDITOR = "nvim"
$env.VISUAL = "nvim"
$env.config.buffer_editor = "nvim"

$env.PAGER = "less"
$env.LESS = "-R"

$env.PATH = (
    $env.PATH
    | prepend $"($env.HOME)/.local/bin"
    | prepend $"($env.HOME)/my-rice/scripts"
    | prepend $"($env.HOME)/go/bin"
)

# fnm
$env.PATH = ($env.PATH | prepend $"($env.HOME)/.local/share/fnm")

load-env (
fnm env --shell bash
| lines
| str replace 'export ' ''
| str replace -a '"' ''
| split column "="
| rename name value
| where name != "FNM_ARCH" and name != "PATH"
| reduce --fold {} {|it, acc|
$acc | upsert $it.name $it.value
}
)

$env.PATH = (
$env.PATH
| prepend $"($env.FNM_MULTISHELL_PATH)/bin"
)
