-- What needs you, as a question of the Rex apps themselves: every app that is open shows it, and the first
-- answer counts. `rex do toron_asks_you dir=/path/to/project`, or from the command palette.
rex.action{
  name = "toron_asks_you", title = "What needs you", category = "toron", args = { dir = "string" },
  run = function(ctx, args)
    local function toron(words) return rex.exec(words, { cwd = args.dir, timeout = 10 }) end
    local r = toron{ "toron", "board", "400" }
    if not (r and r.ok) then error("toron is not running there", 0) end
    local need, text = nil, {}
    for _, l in ipairs(rex.json.decode(r.stdout).lines) do
      if #l.keys > 0 or (need and l.id == need.id) then
        need = need or l
        if l.id ~= need.id then break end
        text[#text + 1] = l.bits[#l.bits].text
      end
    end
    if not need then return { asked = false } end
    local items = {}
    for i, k in ipairs(need.keys) do items[i] = { id = k.key, title = text[#text - #need.keys + i] } end
    local got, why = rex.ui.pick{ title = table.concat(text, " ", 2, #text - #need.keys), items = items, allow_other = true, timeout = 3600 }
    if not got then return { asked = true, why = why } end
    local words = { "toron" }
    if type(got) == "table" then for _, w in ipairs(need.say) do words[#words + 1] = w == "{}" and got.text or w end
    else for _, w in ipairs(need.keys[tonumber(got)].does) do words[#words + 1] = w end end
    local done = toron(words)
    return { asked = true, ok = done.ok, said = done.stderr }
  end,
}
