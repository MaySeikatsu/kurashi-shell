-- The installed applications, as the launcher's answer names them, and the dock's tiles.
local D = require("ui/daemon")
local H = require("ui/here")
local S = require("ui/screens")
local P = {}

local all, count, asked, readers = {}, 0, -10, {}
function P.norm(id) return ((id or ""):lower():gsub("%.desktop$", "")) end
-- Takes the applications out of a launcher's answer.
function P.learn(items)
    local had = count
    for _, i in items or {} do
        if i.kind == "app" then
            local key = P.norm(i.id)
            if not all[key] then count += 1 end
            all[key] = { id = i.id, name = i.name, icon = (i.icon_path or "") ~= "" and i.icon_path or i.icon or "" }
        end
    end
    if count ~= had then for view in readers do D.touch(view) end end
end
local function tail(key) return key:match("[^.]*$") end
function P.find(id)
    D.reading(readers)
    if count == 0 and os.clock() - asked > 3 then
        asked = os.clock()
        D.query("launcher", "", function(ok, got) if ok then P.learn(got) end end)
    end
    local key = P.norm(id)
    if all[key] then return all[key] end
    for k, app in all do if tail(k) == tail(key) then return app end end
    return nil
end
function P.launch(id) H.request("dock-" .. P.norm(id), "launcher.launch", { id = id }, "dock.error.launch") end

function P.tiles(output)
    local out, by = {}, {}
    local function tile(id, pinned)
        local app = P.find(id)
        local key = P.norm(app and app.id or id)
        if not by[key] then
            by[key] = { key = key, id = app and app.id or "", name = app and app.name or (id:gsub("%.desktop$", "")), icon = app and app.icon ~= "" and app.icon or id, pinned = pinned, windows = {} }
            out[#out + 1] = by[key]
        end
        return by[key]
    end
    for _, id in D.set("dock.pinned", output) or {} do if id ~= "" then tile(id, true) end end
    local running = D.set("dock.show_running", output) ~= false
    for _, w in D.doc("svc.workspaces").windows or {} do
        if (w.app_id or "") ~= "" then table.insert(tile(w.app_id, false).windows, w) end
    end
    local list = {}
    for _, t in out do if t.pinned or running then list[#list + 1] = t end end
    return list
end

return P
