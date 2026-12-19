-- Static keybinds — not theme-dependent.
-- Copied as-is into generated/current/ on every `generate-theme` run
-- and required from hyprland.lua via require("keybinds").

local mainMod = "SUPER"
local secondMod = "SUPER+SHIFT"

hl.bind(mainMod .. "+RETURN", hl.dsp.exec_cmd("ghostty"))
hl.bind(mainMod .. "+Q", hl.dsp.window.close())
hl.bind(mainMod .. "+SPACE", hl.dsp.exec_cmd("rofi -show drun"))
hl.bind(mainMod .. "+B", hl.dsp.exec_cmd("zen-browser"))
hl.bind(mainMod .. "+F", hl.dsp.window.float({ action = "toggle" }))
hl.bind(mainMod .. "+T", hl.dsp.exec_cmd("~/my-rice/scripts/rice pick"))
hl.bind(mainMod .. "+V", hl.dsp.exec_cmd("~/my-rice/scripts/clipboard"))
hl.bind(mainMod .. "+M", hl.dsp.exec_cmd("ghostty --title='Monitor Setup' -e ~/my-rice/scripts/monitor-menu"))
hl.bind(mainMod .. "+L", hl.dsp.exec_cmd("~/my-rice/scripts/lock"))
hl.bind(secondMod .. "+R", function()
	hl.exec_cmd("pgrep -x waybar >/dev/null && pkill -x waybar || waybar >/dev/null 2>&1 &")
	hl.dispatch(hl.dsp.no_op())
end)
hl.bind(secondMod .. "+F", hl.dsp.exec_cmd("nemo"))
hl.bind(secondMod .. "+W", hl.dsp.exec_cmd("chromium --app=https://web.whatsapp.com"))
hl.bind(secondMod .. "+T", hl.dsp.exec_cmd("~/my-rice/scripts/theme-menu"))
hl.bind(secondMod .. "+P", hl.dsp.exec_cmd("~/my-rice/scripts/wallpaper-menu"))
for i = 1, 9 do
	local key = tostring(i)
	hl.bind(mainMod .. "+" .. key, hl.dsp.focus({ workspace = key }))
	hl.bind(secondMod .. "+" .. key, hl.dsp.window.move({ workspace = key }))
end

-- Expand the active window to fill its workspace (bar stays visible); again to restore
hl.bind(mainMod .. "+E", hl.dsp.window.fullscreen({ mode = "maximized", action = "toggle" }))

-- Resize the active window in steps (hold to repeat). The arrow pushes the border that
-- way: a window on the left grows with right and shrinks with left, one on the right
-- does the opposite; same for top/bottom. Middle and floating windows grow with right/down.
local resizeStep = 40

-- Keep stacked/side-by-side splits as they are; otherwise resizing past square
-- makes Hyprland rearrange the windows.
hl.config({ dwindle = { preserve_split = true } })

local function hasNeighbourAfter(win, axis)
	local edge = win.at[axis] + win.size[axis]
	for _, other in ipairs(hl.get_workspace_windows(win.workspace)) do
		if not other.floating and other.at[axis] >= edge then
			return true
		end
	end
	return false
end

local function resizeActive(axis, amount)
	local function resizeBy(value)
		local delta = { x = 0, y = 0, relative = true }
		delta[axis] = value
		hl.dispatch(hl.dsp.window.resize(delta))
	end

	return function()
		local win = hl.get_active_window()
		if not win then
			return
		end
		local wanted = amount
		if not win.floating and not hasNeighbourAfter(win, axis) then
			wanted = -amount
		end

		-- Which border Hyprland moves for a middle window depends on the split tree,
		-- so check the result and reverse it if it went the wrong way.
		local before = win.size[axis]
		resizeBy(amount)
		local change = hl.get_active_window().size[axis] - before
		if change * wanted < 0 then
			resizeBy(amount > 0 and -(math.abs(change) + math.abs(amount)) or math.abs(change) + math.abs(amount))
		end
	end
end

hl.bind(mainMod .. "+RIGHT", resizeActive("x", resizeStep), { repeating = true })
hl.bind(mainMod .. "+LEFT", resizeActive("x", -resizeStep), { repeating = true })
hl.bind(mainMod .. "+DOWN", resizeActive("y", resizeStep), { repeating = true })
hl.bind(mainMod .. "+UP", resizeActive("y", -resizeStep), { repeating = true })

-- Move the active window around inside its workspace. Without the fallback
-- disabled, a window at the edge would jump to the next monitor.
hl.config({ binds = { window_direction_monitor_fallback = false } })
for key, dir in pairs({ LEFT = "l", RIGHT = "r", UP = "u", DOWN = "d" }) do
	hl.bind(secondMod .. "+" .. key, hl.dsp.window.move({ direction = dir }))
end

-- Move the current workspace, with all its windows, to the monitor in that direction
for key, dir in pairs({ LEFT = "l", RIGHT = "r", UP = "u", DOWN = "d" }) do
	hl.bind(secondMod .. "+ALT+" .. key, hl.dsp.workspace.move({ monitor = dir }))
end

-- Volume controls
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+"))
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"))
hl.bind("XF86AudioMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"))

-- Screenshots
hl.bind(mainMod .. "+SHIFT+S", hl.dsp.exec_cmd("~/my-rice/scripts/screenshot area"))
hl.bind(mainMod .. "+S", hl.dsp.exec_cmd("~/my-rice/scripts/screenshot full"))
hl.bind(mainMod .. "+CTRL+S", hl.dsp.exec_cmd("~/my-rice/scripts/screenshot clipboard"))
