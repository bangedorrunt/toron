-- toron's board as a block of Rex. It knows no rule of toron: `toron board` says what stands there and what
-- each key does; this draws it, keeps what is chosen and typed, and hands the words back.
local look = {
  strong = rex.tui.style{ bold = true }, soft = rex.tui.style{ fg = { light = "#6b7280", dark = "#8b93a3" } },
  need = rex.tui.style{ fg = { light = "#b45309", dark = "#f5a524" }, bold = true }, work = rex.tui.style{ fg = { light = "#2563eb", dark = "#6ea8fe" } },
  done = rex.tui.style{ fg = { light = "#15803d", dark = "#5fd38d" } }, chosen = rex.tui.style{ bg = { light = "#e8edf6", dark = "#2a3040" } },
}
local plain = rex.tui.style{}

local function toron(self, words)
  return rex.exec({ rex.settings.toron or "toron", (table.unpack or unpack)(words) }, { cwd = self.options.dir, timeout = 10 })
end

local function chosen(self)
  for _, l in ipairs(self.board.lines) do if l.id ~= "" and l.id == self.state.at then return l end end
  return { keys = {}, enter = {}, say = self.board.say, hint = self.board.hint }
end

-- What needs you is chosen by itself, and what was chosen stays so.
local function look_again(self)
  local size = (rex.fs.stat(self.options.dir .. "/.toron/log") or {}).size
  local now = rex.time.monotonic()
  -- A toron that was killed writes nothing more: it is asked every few seconds all the same.
  if size == self.size and self.wide == self.drawn and now - (self.asked or 0) < 3 then return end
  self.asked = now
  local r = toron(self, { "board", tostring(self.wide) })
  self.away = not (r and r.ok)
  if not self.away then
    self.size, self.drawn = size, self.wide
    local had = self.board.needs
    self.board = rex.json.decode(r.stdout)
    if self.board.needs > had then self:emit("needs_you", { count = self.board.needs }) end
    local top, still
    for _, l in ipairs(self.board.lines) do if l.id ~= "" then top = top or l.id; still = still or l.id == self.state.at end end
    if self.state.text == "" and self.board.needs > 0 and (self.board.needs > had or not still) then self.state.at = top; self.since = rex.time.monotonic()
    elseif not still then self.state.at = nil end
  end
  self:redraw()
end

local function said(r) return { ok = r ~= nil and r.ok, why = r and r.stderr or "" } end

local function does(self, words)
  if #words == 0 then return end
  local r = toron(self, words)
  self.word = r and not r.ok and (r.stderr:gsub("^toron: ", ""):gsub("\n.*", "")) or nil
  look_again(self)
end

local function walk(self, by)
  local all, at = { "" }, 1
  for _, l in ipairs(self.board.lines) do if l.id ~= "" and l.id ~= all[#all] then all[#all + 1] = l.id; if l.id == self.state.at then at = #all end end end
  self.state.at = all[(at - 1 + by) % #all + 1]; self.since = nil
end

rex.block_type{
  name = "dev.toron.board.project", title = "toron", description = "What needs you in a project, and who is at work there",
  options = { dir = "string" }, events = { needs_you = { count = "number" } },
  create = function(self)
    self.board = { lines = {}, needs = 0, say = {}, hint = "" }; self.wide = self.state.wide or 40
    self.state.text = self.state.text or ""
    self.field = rex.tui.field{ text = self.state.text }
    self:set_title("toron")
    self:after(0, look_again); self:every(0.25, look_again)
  end,
  key = function(self, ev)
    self.word = nil
    local on = chosen(self)
    if ev.key == "up" then walk(self, -1) elseif ev.key == "down" then walk(self, 1)
    elseif ev.key == "escape" or ev.key == "esc" then self.field = rex.tui.field{ text = "" }; self.state.text = ""; self.size = nil
    elseif ev.key == "enter" then
      local text = self.field.text:match("^%s*(.-)%s*$")
      if text == "" then return does(self, on.enter) end
      if #on.say == 0 then self.word = on.hint; return end
      local words = {}
      for i, w in ipairs(on.say) do words[i] = w == "{}" and text or w end
      self.field = rex.tui.field{ text = "" }; self.state.text = ""; self.size = nil
      does(self, words)
    else
      if self.field.text == "" then for _, k in ipairs(on.keys) do if k.key == ev.key then
        -- What you were about to answer may have gone, and another come in its place.
        if not self.since or rex.time.monotonic() - self.since > 0.7 then does(self, k.does) end
        return
      end end end
      self.field:key(ev); self.state.text = self.field.text
    end
    self:redraw()
  end,
  methods = {
    -- For agents and other programs: what stands there, and your word, as if you typed it here.
    board = function(self) return self.board end,
    ask = { args = { to = "string", text = "string" }, run = function(self, a) return said(toron(self, { "ask", a.text, "--to", a.to })) end },
    answer = { args = { ask = "number", text = "string" }, run = function(self, a) return said(toron(self, { "answer", tostring(a.ask), a.text })) end },
  },
  draw = function(self, f)
    if self.wide ~= f.width then self.wide = f.width; self.state.wide = f.width end
    local tall = f.height - 2
    f:row(tall + 1):print(1, 1, look.work, " › ", look.soft, self.away and "toron is not running here: toron up" or self.word or chosen(self).hint)
    f:row(tall + 2):field(self.field)
    local at = 0
    for i, l in ipairs(self.board.lines) do if l.id ~= "" and l.id == self.state.at then at = i end end
    local from = math.max(0, at - tall)
    for y = 1, tall do
      local l = self.board.lines[from + y]
      if not l then break end
      local row, x = f:row(y), 1
      for _, b in ipairs(l.bits) do x = row:print(x, 1, self.away and look.soft or look[b.look] or plain, b.text) end
      if l.id ~= "" and l.id == self.state.at then row:apply(look.chosen) end
    end
  end,
}
