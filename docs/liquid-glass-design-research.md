# Liquid Glass OS GUI Design Research & Aether AI OS (`ai-shell`) Implementation Guide

> **Purpose:** This document outlines the optical principles, accessibility & laptop battery/GPU constraints, and concrete CSS/component architecture of the **Light Liquid Glass** visual language used in **Aether AI OS** (`ai-shell` — GTK4 + `gtk4-layer-shell` + WebKitGTK 6.0 + Wayland).

---

## 1. What Is Liquid Glass? (Beyond Classic Glassmorphism)

Classic **Glassmorphism** combined a static `backdrop-filter: blur()` with a flat translucent border (`rgba(...)` + `1px solid`). Modern **Liquid Glass** treats floating OS control layers as a **real-time optical metamaterial** rather than flat translucent rectangles:

| Property | Classic Glassmorphism | Liquid Glass (Modern OS Metamaterial) |
| :--- | :--- | :--- |
| **Optical Behavior** | Flat Gaussian blur only | **Optical lensing / chromatic rim glint**: edge highlights and crisp refractive borders |
| **Edge & Light Response** | Uniform 1px flat border | **Specular rim highlights**: Fresnel-inspired top/left inner highlight + subtle bottom depth shadow |
| **Color & Contrast** | Fixed `rgba()` fill | **Adaptive tinting (`color-mix`)**: subtle ambient aura & state-aware color spill (emerald/violet/amber) |
| **Geometry & Motion** | Rigid rectangular boxes | **Fluid morphing & concentricity**: nested radii follow `r_inner = max(0, r_outer - padding)` |
| **Depth Cue** | Single box shadow | **Scroll-edge separation**: floating capsules maintain crisp contrast over scrolling content |

### Four Physical Building Blocks
1. **Optical Lensing & Glint:** Curved glass concentrates light along edges. While WebGPU/WGSL can calculate per-pixel Snell refraction, **WebKitGTK-safe CSS** models this reliably with multi-layer specular `box-shadow` rims and `::before` chromatic/Fresnel edge glints.
2. **Specular Rim Highlights:** Top/left crisp inner highlights (`inset 0 1px 1px ...`) paired with subtle bottom shading (`inset 0 -1px 2px ...`) create unmistakable tactile thickness.
3. **Adaptive Tinting:** Combining `saturate(150%–180%)` with `color-mix(in srgb, ...)` prevents washed-out "muddy gray" blur while reflecting live voice/security states (`listening`, `streaming`, `approval`).
4. **Concentricity:** Every nested card, pill, and input honors concentric corner geometry (`outer radius - padding = inner radius`).

---

## 2. OS-Level Layer Separation

Following modern spatial OS guidelines, **Floating Control Surfaces** and **Primary Content Surfaces** are strictly separated:

```text
┌─────────────────────────────────────────────────────────────┐
│ LAYER 2: Floating Controls, Telemetry & Decision Surfaces   │
│ (Liquid Glass APPLIED — crisp specular rim, translucent)    │
│  • VoicePill (.voice-pill-dock)                             │
│  • Top Telemetry Pills (.topbar-pill)                       │
│  • Command Palette (Ctrl+K) & Quick Control Popover         │
│  • Tier-2 Security Approval Modal (Amber Rim)               │
│  • Dynamic Installed-Apps Dock                              │
└─────────────────────────────────────────────────────────────┘
                              ▲
                     (Content flows beneath)
                              │
┌─────────────────────────────────────────────────────────────┐
│ LAYER 1: Primary Reading & Dense Content Surfaces           │
│ (Liquid Glass NOT applied — high-contrast crisp opaque)     │
│  • Settings & Audit Log panels, tables, and form inputs     │
│  • Generative UI card bodies & file listings                │
│  • Native Wayland application windows (Ghostty, Zed, etc.)  │
└─────────────────────────────────────────────────────────────┘
```

### Rules of Thumb
- **Apply Liquid Glass to:** `VoicePill`, floating top telemetry pills, `Ctrl+K` Command Palette shell, Quick Control popover frame, and the Tier-2 Approval modal frame.
- **Do NOT apply Glass-on-Glass to:** Dense text bodies, audit tables, file lists, or native Wayland application windows. Stacking multiple blurred panels degrades both readability and laptop GPU battery life.

---

## 3. Accessibility, Readability & Laptop Battery / WebKitGTK Constraints

### 3.1. WCAG Contrast Discipline
- Normal text maintains **≥ 4.5:1** contrast; large text, primary icons, and interactive borders maintain **≥ 3:1** contrast even against bright daylight wallpaper gradients.
- High-opacity white/frosted scrims (`rgba(255, 255, 255, 0.78–0.94)`) sit beneath all dense text and form controls so readability never depends on what is behind the window.

### 3.2. Automatic Low-Power & Reduced-Transparency Degradation
Because Aether AI OS targets real laptops (`batteryPercent` is tracked live via `UPower`):
1. **`prefers-reduced-transparency: reduce` and `prefers-contrast: more`:** Automatically disables `backdrop-filter` and elevates surfaces to crisp opaque fills with sharper borders.
2. **`prefers-reduced-motion: reduce`:** Disables pulse rings, ambient glow transitions, and morph animations.
3. **Low Battery Mode (`batteryPercent < 20%` or manual Power Save toggle):** Adds `.power-save` to `.ai-shell-root`, pausing heavy backdrop blur passes and disabling always-on wake-word listening.

### 3.3. WebKitGTK / GTK4 / Wayland Rendering Notes
`services/aios-shell-host` hosts a full-screen `WebKitWebView` inside a `gtk4-layer-shell` surface:
- **Avoid `backdrop-filter: url(#svg-filter)` (`<feDisplacementMap>`):** Only reliably supported in Chromium/Blink and incurs heavy per-frame fragment shader cost on 2× HiDPI laptop panels.
- **Use Hardware-Accelerated CSS Primitives:** Keep `backdrop-filter: blur(...) saturate(...)` static (never animate the blur radius itself!), animate only compositor-friendly properties (`transform`, `opacity`), and keep simultaneous blurred area below ~35% of the viewport.

---

## 4. System-Wide Theme Consistency for Third-Party Applications

To ensure newly installed Linux applications match the **Light Liquid Glass** aesthetic seamlessly, `os-build/scripts/stage-rootfs-overlay.sh` deploys cohesive light-theme defaults across the OS:
- **GTK3 & GTK4:** `/etc/gtk-3.0/` and `/etc/gtk-4.0/` (`Adwaita:light` + Inter font + soft rounded light surfaces)
- **dconf / Desktop Portal:** `color-scheme='prefer-light'` so libadwaita, Electron, and Flatpak apps automatically follow Aether's daylight palette
- **Terminals & Editors:** Pre-configured Light themes for **Ghostty** (`/etc/skel/.config/ghostty/config`), **Foot** (`/etc/xdg/foot/foot.ini`), **VS Code** (`/etc/skel/.config/Code/User/settings.json`), and **Chrome/Chromium** managed policies
- **Typography:** System-wide **Inter** (UI) and **JetBrains Mono** (code/logs) configured via Fontconfig (`65-aether-fonts.conf`)

---

## 5. Verification Checklist

1. **Single-Glass-Layer Rule:** No double `backdrop-filter` stacking inside cards or modals.
2. **Content Contrast:** All tables, forms, logs, and file explorers sit on crisp high-contrast surfaces.
3. **WebKitGTK Compatibility:** Specular rims and light refractions rely strictly on standard hardware-accelerated CSS properties.
4. **HiDPI & Battery Safety:** `.power-save` and `prefers-reduced-transparency` fallbacks are active and verified.
