-- 丝线内置 Lua 5.4 示例插件（无需安装外部 Lua，保存后立即生效）

local EASE_IN_OUT = { Bezier = { cx1 = 0.42, cy1 = 0.0, cx2 = 0.58, cy2 = 1.0 } }

function execute(req)
    local skel = req.skeleton
    if req.action_id == "flip_facing" then
        local root = skel.bones[1]
        if not root then
            return { ok = false, message = "当前骨架没有根骨骼" }
        end
        root.setup.scale_x = -(root.setup.scale_x or 1.0)
        local dir = root.setup.scale_x < 0 and "向左" or "向右"
        return {
            ok = true,
            message = "Lua 插件已翻转根骨骼朝向 -> " .. dir,
            skeleton = skel,
        }
    elseif req.action_id == "add_sway_anim" then
        local bone_idx0 = req.selected_bone or 0
        if not skel.bones[bone_idx0 + 1] then
            bone_idx0 = 0
        end
        local bone = skel.bones[bone_idx0 + 1]
        if not bone then
            return { ok = false, message = "当前骨架没有可用骨骼" }
        end
        local base_rot = bone.setup.rotation or 0.0
        local anim = {
            name = "lua_sway",
            duration = 1.6,
            bone_tracks = {
                {
                    bone_index = bone_idx0,
                    translate = seric.array({}),
                    rotate = {
                        { time = 0.0, value = base_rot, curve = EASE_IN_OUT },
                        { time = 0.4, value = base_rot + 8.0, curve = EASE_IN_OUT },
                        { time = 1.2, value = base_rot - 8.0, curve = EASE_IN_OUT },
                        { time = 1.6, value = base_rot, curve = "Linear" },
                    },
                    scale = seric.array({}),
                    shear = seric.array({}),
                },
            },
            slot_tracks = seric.array({}),
            deform_tracks = seric.array({}),
            ik_tracks = seric.array({}),
            draw_order = seric.array({}),
            events = seric.array({}),
        }

        local replaced = false
        for i, existing in ipairs(skel.animations) do
            if existing.name == anim.name then
                skel.animations[i] = anim
                replaced = true
                break
            end
        end
        if not replaced then
            table.insert(skel.animations, anim)
        end

        return {
            ok = true,
            message = "Lua 5.4 已为骨骼「" .. bone.name .. "」生成摇摆动画 lua_sway (1.6s)",
            skeleton = skel,
        }
    end

    return { ok = false, message = "未知 Lua 插件动作: " .. tostring(req.action_id) }
end
