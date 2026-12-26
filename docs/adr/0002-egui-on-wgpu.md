# 0002: egui on wgpu

**Decided** by xCy, 2026-12-26: "lets keep evevoid to egui for now see how it turns out". gpui was the alternative that was offered; it stays one.

egui 0.38 and eframe on wgpu 30 draw through Vulkan. The skin does not use egui's own widget painting: `evo-ui` collects axis-aligned rectangles and notched polygons snapped to physical pixels and hands them to egui as shapes, with tessellation set to no feathering and square corners. So egui is the event loop, text layout, input and the retained state; the pixels are xcyOS's.

**Consequence:** an immediate-mode UI redraws from scratch each frame, so it must request repaints only on input, animation or a file change. The app's idle cost is zero for that reason, and the golden pictures can check a whole screen.

**Revisit** if the look needs something egui's layout cannot express, or if a stage-1 desk (large tables, charts) needs a retained scene.
