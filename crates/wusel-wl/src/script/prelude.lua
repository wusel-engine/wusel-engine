-- SPDX-License-Identifier: GPL-3.0-or-later
-- What scripts of Widelands expect besides the functions of the host.

-- A template can hold texts that are translated only where they are shown.
local plain, marked = string.format, string.marked
string.marked = nil
function string.format(template, ...)
   if type(template) == "string" and template:find("\1", 1, true) then
      return marked(template, ...)
   end
   return plain(template, ...)
end

-- The look belongs to who reads it: the names of the styles are enough.
function styles.as_font(style, text)
   return '<font style=' .. style .. '>' .. text .. '</font>'
end
styles.as_font_from_p = styles.as_font
function styles.open_p(style)
   return '<p style=' .. style .. '>'
end
function styles.open_p_with_attr(style, attributes)
   return '<p style=' .. style .. ' ' .. attributes .. '>'
end
function styles.close_p()
   return '</p>'
end
function styles.as_paragraph(style, text)
   return styles.open_p(style) .. text .. '</p>'
end
function styles.as_p_with_attr(style, attributes, text)
   return styles.open_p_with_attr(style, attributes) .. text .. '</p>'
end
function styles.color(name)
   return name
end

path = {}
function path.dirname(p)
   return p:match("^(.*/)[^/]*$") or ""
end
function path.basename(p)
   return p:match("([^/]*)$")
end

-- The window of a campaign's player. What it shows comes from the client, what
-- scripts do with it goes there as a wish.
local ui = wl.ui
local get, wish, tell = ui.get, ui.wish, ui.tell
ui.get, ui.wish, ui.tell = nil, nil, nil

function ui.is_rtl()
   return false
end
function ui.get_user_input_allowed()
   return get("input")
end
function ui.set_user_input_allowed(on)
   wish("input", on)
end
function ui.get_ingame_shortcut_help()
   return ""
end
ui.get_editor_shortcut_help = ui.get_ingame_shortcut_help

-- A tab or a button.
local Part = { width = 0, height = 0, visible = true, enabled = true }
function Part:click()
   wish("press", self.window, self.name)
end
function Part:indicate()
end
function Part.__index(part, key)
   if key == "active" then
      return get("tab", part.window, part.name)
   end
   return Part[key]
end
local function part_of(window, name)
   return setmetatable({ window = window, name = name }, Part)
end

-- Every button is there; one that is not does nothing.
local function buttons_of(window)
   return setmetatable({}, { __index = function(_, name) return part_of(window, name) end })
end

local Window = { width = 0, height = 0, position_x = 0, position_y = 0, visible = true }
function Window:close()
   wish("close", self.name)
end
Window.click = Window.close
function Window:indicate()
end
function Window.__index(window, key)
   if key == "tabs" then
      local all = {}
      for _, name in ipairs(get("tabs", window.name)) do
         all[name] = part_of(window.name, name)
      end
      return all
   elseif key == "buttons" then
      return buttons_of(window.name)
   end
   return Window[key]
end

-- The lists of the toolbar.
local List = { no_of_items = 4, width = 0, height = 0, visible = true, enabled = true }
function List:open()
   wish("menu", self.name)
end
function List:highlight_item(n)
   wish("menu", self.name, n)
end
function List:select()
   wish("choose", self.name)
end
function List:indicate()
end
function List:indicate_item()
end
function List.__index(menu, key)
   if key == "expanded" then
      for _, name in ipairs(get("windows")) do
         if name == menu.name then
            return true
         end
      end
      return false
   end
   return List[key]
end

local View = {}
local timers, shown = {}, nil
function View:close()
   wl.leave()
end
function View:click(field)
   wish("click", field)
end
function View:start_road_building(flag)
   wish("road", flag.fields[1])
end
function View:abort_road_building()
   wish("no_road")
end
function View:scroll_to_field(field)
   wish("look", field)
end
function View:scroll_to_map_pixel(x, y)
   wish("look", x, y)
end
function View:is_visible(field)
   return get("visible", field)
end
function View:mouse_to_field(field)
   wish("point", field)
end
-- Where something is only the client knows: this one is remembered for the
-- pointer, which goes there next.
function View:get_descendant_position(part)
   shown = part
   return 0, 0
end
function View:mouse_to_pixel()
   if shown then
      wish("point_at", shown.window or "", shown.name or "")
   end
   shown = nil
end
function View:indicate()
end
function View:update()
end
function View:add_plugin_timer(action, pause, name)
   local timer = { active = true, interval = pause, next_run = wl.Game().time + pause }
   timers[name] = timer
   wl.Game():launch_coroutine(coroutine.create(function()
      while timers[name] == timer do
         if timer.active and wl.Game().time >= timer.next_run then
            timer.next_run = wl.Game().time + timer.interval
            load(action)()
         end
         coroutine.yield(wl.Game().time + 200)
      end
   end))
end
function View:remove_plugin_timer(name)
   timers[name] = nil
end
function View:get_plugin_timer(name)
   return timers[name]
end

local view = setmetatable({}, {
   __index = function(_, key)
      if key == "windows" then
         local all = {}
         for _, name in ipairs(get("windows")) do
            all[name] = setmetatable({ name = name }, Window)
         end
         return all
      elseif key == "buttons" then
         return buttons_of("")
      elseif key == "dropdowns" then
         return setmetatable({}, { __index = function(_, name) return setmetatable({ name = name, window = "" }, List) end })
      elseif key == "tabs" then
         return {}
      elseif key == "center_map_pixel" then
         return { x = get("x"), y = get("y") }
      elseif View[key] then
         return View[key]
      end
      return get(key)
   end,
   __newindex = function(_, key, value)
      if key == "buildhelp" or key == "census" or key == "statistics" then
         wish(key, value)
      end
   end,
})
function ui.MapView()
   return view
end

wl.map = {}
function wl.map.Field(x, y)
   return wl.Game().map:get_field(x, y)
end
function wl.map.Map()
   return wl.Game().map
end
wl.game.Player = function(n)
   for _, p in ipairs(wl.Game().players) do
      if p.number == n then
         return p
      end
   end
   error("there is no player " .. tostring(n))
end

-- What scripts keep for later scenarios, as Lua.
local function source(v)
   if type(v) == "table" then
      local parts = {}
      for k, x in pairs(v) do
         parts[#parts + 1] = "[" .. source(k) .. "]=" .. source(x)
      end
      return "{" .. table.concat(parts, ",") .. "}"
   elseif type(v) == "string" then
      return plain("%q", v)
   end
   return tostring(v)
end

-- Methods of the host's objects that are easier to write here.
wl.methods = {
   ["Player.message_box"] = function(player, title, text, options)
      while get("tale") do
         coroutine.yield(wl.Game().time + 100)
      end
      options = options or {}
      local number = tell(player, title, text, options)
      while options.modal ~= false and get("tale") == number do
         coroutine.yield(wl.Game().time + 10)
      end
   end,
   ["Game.save_campaign_data"] = function(game, campaign, scenario, data)
      game:keep_campaign_data(campaign, scenario, source(data))
   end,
   ["Game.read_campaign_data"] = function(game, campaign, scenario)
      local kept = game:kept_campaign_data(campaign, scenario)
      return kept and load("return " .. kept, "kept", "t", {})()
   end,
}
