local M = {}
local terminal_buf

function M.toggle()
	if terminal_buf and vim.api.nvim_buf_is_valid(terminal_buf) then
		local win = vim.fn.bufwinid(terminal_buf)
		if win ~= -1 then
			vim.api.nvim_win_hide(win)
			return
		end
	else
		terminal_buf = nil
	end

	vim.cmd("botright 15split")
	if terminal_buf then
		vim.api.nvim_win_set_buf(0, terminal_buf)
	else
		vim.cmd("enew")
		terminal_buf = vim.api.nvim_get_current_buf()
		-- Match Ghostty's Nushell without changing the shell used by plugins.
		local shell = vim.fn.executable("nu") == 1 and vim.fn.exepath("nu") or vim.o.shell
		vim.fn.jobstart({ shell }, { term = true })
		vim.bo.bufhidden = "hide"
	end
	vim.cmd("startinsert")
end

return M
