# quilt

A finite, large 2D spatial Wayland compositor built in Rust with Smithay—designed for coding, research, and expressive spatial memory.

---

## 1. Core Philosophy

- **Spatial permanence over disposable windows:** Windows stay where you put them instead of being constantly closed and reopened. Discarding something is a deliberate act, not the default.
- **Meaning through space, not folder trees:** Work organizes itself into physical "piles" and recognizable cluster shapes (like reading code silhouettes on an IDE minimap), mirroring how people naturally use desks, tables, and bags.
- **Finite, very large 2D canvas:** Expansive enough to hold weeks of work across distinct clusters, yet bounded enough to feel like a real place rather than an endless void.
- **Built for coding & research:** Focused on everyday productivity tools (terminals, editors, browsers, PDFs, notes) rather than heavy 3D/gaming workloads, leaning into a rich GUI era alongside LLMs.
- **Long-term horizon:** Start as a real compositor for preexisting apps, while leaving room for non-rectangular, decomposed spatial apps and inter-app "shared context" (e.g., feeding connected windows into an LLM).

---

## 2. UX & Interaction Model

- **Navigation:** Smooth panning and continuous zooming (initially via modifier commands like `Super + scroll` to zoom and `Super + drag` to pan, evolving toward more gestural controls).
- **The 50% Zoom Threshold:**
  - **Above 50%:** Windows are live and interactable.
  - **At or below 50%:** Windows are *not* interactable inside—only movable/rearrangeable on the canvas.
  - **Deliberate zoom:** Clicking never auto-zooms; changing zoom level is always an intentional action.
- **Game-Inspired Wayfinding:** A live minimap overlay showing window silhouettes and your current viewport, plus spatial cues so you can orient yourself across the canvas at a glance.
- **Offloaded Lifecycle (Sleeping & Ghost Windows):** Off-screen inactive windows and post-reboot layouts leave a visual capture ("ghost" screenshot/texture) in place on the canvas to preserve shapes and continuity, waking/reviving on demand when you navigate back.
- **Tactile Grouping (Magnetic Snap):** Double-bouncing a window against another in quick succession triggers a gentle magnetic attraction; holding snaps them together so they move as one cluster. Purely physical grouping comes first; optional functional/shared-context protocols come later.

---

## 3. Technical Direction & Learning Goals

- **Stack:** Rust + [Smithay](https://github.com/Smithay/smithay).
- **Approach:** Start with the fundamentals in a nested window (`winit` backend) and learn compositor internals step by step—event loops (`calloop`), Wayland surface & input routing, GPU rendering/scaling, and eventually bare-metal `DRM/KMS` + `libinput`.

---

## 4. High-Level Roadmap

### Phase 0 — Nested Foundation
- Initialize the Rust + Smithay project running inside a nested window (`winit`).
- Learn core Smithay plumbing: `calloop` event loop, Wayland socket/client lifecycle, basic rendering, and pointer/keyboard input.
- **Goal:** Launch and interact with a real Wayland app inside `quilt`.

### Phase 1 — Playable 2D Canvas *(v1 Milestone)*
- Establish the finite 2D world coordinate space and camera (position + zoom scale).
- Spawn multiple windows and move them freely anywhere on the canvas.
- Implement panning, continuous zooming, and the **50% interactable vs. rearrange-only threshold**.
- **Success criteria:** Spawning, placing, moving, panning, and zooming all feel workable enough to test the spatial feel.

### Phase 2 — Wayfinding & Minimap
- Render a game-style minimap showing window silhouettes and the active viewport rectangle.
- Support quick navigation from the minimap and add subtle spatial cues (e.g., canvas edges, jump-to-100% / recenter helpers).

### Phase 3 — Bare-Metal Daily Driver (`DRM/KMS`)
- Wire up the native `DRM/KMS` + `libinput` backend so `quilt` runs directly on a TTY.
- Handle real output setup, monitors, and basic daily-driver essentials so you can live in `quilt` for coding and research.

### Phase 4 — Permanence & Sleeping Windows
- Persist the spatial layout map (window positions, sizes, launch metadata, and visual captures) across reboots.
- Capture and render visual "ghost" imprints for dormant/unloaded windows.
- Implement staged sleep/revive—starting simple (e.g., ghost capture + relaunch or process freeze) and iterating on richer state restoration informed by real daily-driver friction.

### Phase 5 — Tactile Connections & Future Horizon
- Build the double-bounce magnetic attraction animation, snapping, and locked window clusters.
- Explore custom Wayland protocols for decomposed/non-rectangular apps and inter-app shared context.

---

## 5. Known Risks to Watch

- **Sleep & state restoration on Linux:** Freezing processes (`SIGSTOP`/cgroups) saves CPU but not RAM; killing/relaunching saves RAM but most apps don't expose internal state to the compositor. Tackling this *after* bare-metal keeps the scope grounded in real needs.
- **2D disorientation:** Moving from 1D to 2D + zoom increases the chance of losing your bearings; the minimap and subtle canvas boundaries/landmarks will do heavy lifting here.
- **Text crispness while zoomed:** Scaling window textures smoothly on the GPU looks great in motion, though non-100% text can soften—the 50% threshold naturally encourages reading near 100%.
