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

-- Windows are not part of the match.
wl.ui = {}
function wl.ui.is_rtl()
   return false
end
function wl.ui.MapView()
   return { close = wl.leave }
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
