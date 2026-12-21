---
name: "BongoCat for Rust"
description: "A quiet, desktop-native control instrument for the BongoCat desktop pet."
colors:
  primary: "oklch(56% 0.18 357)"
  primary-hover: "oklch(50% 0.18 357)"
  primary-press: "oklch(46% 0.17 357)"
  accent-light: "oklch(62% 0.19 357)"
  accent-dark: "oklch(68% 0.19 357)"
  accent-tint-light: "oklch(62% 0.19 357 / 10%)"
  accent-tint-dark: "oklch(68% 0.19 357 / 10%)"
  danger: "oklch(56% 0.17 25)"
  danger-hover: "oklch(50% 0.17 25)"
  danger-press: "oklch(46% 0.16 25)"
  success-light: "oklch(46% 0.10 152)"
  success-dark: "oklch(78% 0.12 152)"
  error-light: "oklch(46% 0.14 25)"
  error-dark: "oklch(78% 0.12 25)"
  canvas-light: "oklch(95.8% 0.004 265)"
  canvas-dark: "oklch(18.5% 0.004 265)"
  surface-light: "oklch(100% 0 0)"
  surface-dark: "oklch(23.2% 0.005 265)"
  text-light: "oklch(22.5% 0.006 265)"
  text-dark: "oklch(95.5% 0.003 265)"
  muted-light: "oklch(50% 0.01 265)"
  muted-dark: "oklch(72% 0.008 265)"
  border-light: "oklch(0% 0 0 / 10%)"
  border-dark: "oklch(100% 0 0 / 5%)"
  control-light: "oklch(20% 0.01 265 / 13%)"
  control-dark: "oklch(100% 0 0 / 5%)"
  control-off-light: "oklch(20% 0.01 265 / 24%)"
  control-off-dark: "oklch(100% 0 0 / 8.5%)"
  edge-light: "oklch(20% 0.02 265 / 20%)"
  edge-dark: "oklch(0% 0 0 / 30%)"
typography:
  brand:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 650
    lineHeight: "21.25px"
  page-title:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 650
    lineHeight: "25px"
  metric:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 650
    lineHeight: "25px"
    fontFeature: "'tnum' 1"
  language-title:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: "16.25px"
  section-title:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: "15px"
  label:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: "15px"
  body:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "16px"
  endpoint:
    fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: "15px"
    fontFeature: "'tnum' 1"
rounded:
  track: "2px"
  control: "10px"
  button: "11px"
  summary: "12px"
  pill: "13px"
  surface: "16px"
spacing:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "12px"
  xxl: "16px"
  window: "18px"
components:
  card:
    backgroundColor: "{colors.surface-light}"
    textColor: "{colors.text-light}"
    rounded: "{rounded.surface}"
    padding: "16px"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "#ffffff"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
    padding: "0 16px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "#ffffff"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
    padding: "0 16px"
  button-primary-press:
    backgroundColor: "{colors.primary-press}"
    textColor: "#ffffff"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
    padding: "0 16px"
  button-secondary:
    backgroundColor: "{colors.control-light}"
    textColor: "{colors.text-light}"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
  button-danger:
    backgroundColor: "{colors.control-light}"
    textColor: "{colors.error-light}"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
  button-danger-filled:
    backgroundColor: "{colors.danger}"
    textColor: "#ffffff"
    typography: "{typography.label}"
    rounded: "{rounded.button}"
    height: "44px"
  nav-item-selected:
    backgroundColor: "{colors.accent-tint-light}"
    textColor: "{colors.text-light}"
    typography: "{typography.section-title}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "0 10px"
  toggle:
    backgroundColor: "{colors.accent-light}"
    width: "38px"
    height: "22px"
    rounded: "11px"
  slider-track:
    backgroundColor: "{colors.control-light}"
    width: "376px"
    height: "4px"
    rounded: "{rounded.track}"
  status-badge:
    backgroundColor: "{colors.accent-tint-light}"
    textColor: "{colors.text-light}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    height: "26px"
    padding: "0 10px"
  language-option-selected:
    backgroundColor: "{colors.primary}"
    textColor: "#ffffff"
    typography: "{typography.language-title}"
    rounded: "{rounded.control}"
    height: "56px"
  movement-hint:
    backgroundColor: "{colors.surface-light}"
    textColor: "{colors.text-light}"
    typography: "{typography.label}"
    rounded: "{rounded.summary}"
    height: "32px"
    padding: "0 12px"
---

# Design System: BongoCat for Rust

## Overview

**Creative North Star: "The Quiet Desk Companion"**

BongoCat's settings window is a calm, desktop-native instrument built to sit quietly beside a living desktop pet. The cat model carries the personality; the interface supplies order, clarity, and restraint so the user can adjust behavior without feeling pulled out of the desktop.

Every surface follows the system light/dark appearance and keeps the same geometry: cool neutral layers, a single deep rose action color, 1px borders instead of decorative card shadows, and precise 44px targets. Motion is functional rather than ornamental—state changes respond immediately, while only the toggle hardware keeps a spring. The interface rejects loud gradients, glass blur, one-sided accent bars, card-bevel stacking, and theatrical page transitions.

**Key Characteristics:**

- One committed rose accent against cool neutral light/dark surfaces.
- Flat tonal layering with 1px borders; offset shadows only for floating hints and knob hardware.
- Fixed 640×700 desktop frame with a 184px sidebar and a 376px card content measure.
- 44px minimum interactive targets with explicit default, hover, pressed, focus, disabled, success, and error states.
- State-driven motion: instant section changes and a single spring on toggle movement.
- Five-language geometry: English, Simplified Chinese, Traditional Chinese, Japanese, and Korean share one layout rhythm.

## Colors

The palette is a cool graphite neutral system with one committed rose accent and two semantic text ramps; rose is for action and selection, never for large decorative fields.

### Primary

- **Velvet Rose** (`primary` `oklch(56% 0.18 357)`, `primary-hover` `oklch(50% 0.18 357)`, `primary-press` `oklch(46% 0.17 357)`): the only rose family approved for white text. Use it for primary buttons, selected language/model options, and the Done action.
- **Signal Rose** (`accent-light` `oklch(62% 0.19 357)`, `accent-dark` `oklch(68% 0.19 357)`): non-text indicator rose for 6px dots, active slider fill, switch-on track, and focus rings. It is brighter than the action fill and is never a text background.
- **Signal Rose Wash** (`accent-tint-light` `oklch(62% 0.19 357 / 10%)`, `accent-tint-dark` `oklch(68% 0.19 357 / 10%)`): flat selected-state tint for navigation rows and status badges; keep it at or below 10% for resting surfaces.

### Semantic

- **Signal Ember** (`danger` `oklch(56% 0.17 25)`, `danger-hover` `oklch(50% 0.17 25)`, `danger-press` `oklch(46% 0.16 25)`): filled destructive confirmation only; quiet danger controls use Ember text on the neutral control fill.
- **Quiet Leaf** (`success-light` `oklch(46% 0.10 152)`, `success-dark` `oklch(78% 0.12 152)`): success status copy.
- **Quiet Ember** (`error-light` `oklch(46% 0.14 25)`, `error-dark` `oklch(78% 0.12 25)`): error status copy and quiet danger labels.

### Neutral

- **Cool Canvas** (`canvas-light` `oklch(95.8% 0.004 265)`, `canvas-dark` `oklch(18.5% 0.004 265)`): settings window background.
- **Cool Surface** (`surface-light` `oklch(100% 0 0)`, `surface-dark` `oklch(23.2% 0.005 265)`): cards, sidebar, and the floating Movement Mode hint.
- **Ink** (`text-light` `oklch(22.5% 0.006 265)`, `text-dark` `oklch(95.5% 0.003 265)`): primary text.
- **Muted Ink** (`muted-light` `oklch(50% 0.01 265)`, `muted-dark` `oklch(72% 0.008 265)`): descriptions, section titles, and secondary labels.
- **Hairline** (`border-light` `oklch(0% 0 0 / 10%)`, `border-dark` `oklch(100% 0 0 / 5%)`): 1px card and sidebar borders.
- **Control Rest** (`control-light` `oklch(20% 0.01 265 / 13%)`, `control-dark` `oklch(100% 0 0 / 5%)`): secondary button fill and slider tracks.
- **Control Off** (`control-off-light` `oklch(20% 0.01 265 / 24%)`, `control-off-dark` `oklch(100% 0 0 / 8.5%)`): off switch track and inactive control fill.
- **Knob Edge** (`edge-light` `oklch(20% 0.02 265 / 20%)`, `edge-dark` `oklch(0% 0 0 / 30%)`): 0.5px hairline on slider and switch knobs.

### Named Rules

- **The Single Rose Rule.** Rose is reserved for primary actions, selection, focus, and active state indicators; never wash a large surface with it beyond a 10% tint.
- **The Contrast First Rule.** White text belongs only on `primary`, `primary-hover`, `primary-press`, `danger`, `danger-hover`, and `danger-press`; never put white text on `accent-light` or `accent-dark`.
- **The Semantic Silence Rule.** Success and error colors only mark live status or destructive affordances; ordinary labels and descriptions stay on the neutral text tokens.

## Typography

**Display / Body / Label-Mono Fonts:** Inter with a platform-sans fallback carries all interface text; the mono slot (`ui-monospace`, SF Mono, Consolas, monospace) is restricted to the endpoint value and literal technical strings. No display serif, script, or novelty face belongs in the settings window.

### Hierarchy

- **Brand** (`brand`, 17px/650, 21.25px line height): product name in the header; one step quieter than the page title.
- **Page Title** (`page-title`, 20px/650, 25px line height): active settings section heading.
- **Metric** (`metric`, 20px/650, 25px line height, `tnum`): live character counts; use tabular figures.
- **Language Title** (`language-title`, 13px/600, 16.25px line height): native language names in the selector.
- **Section Title** (`section-title`, 12px/600, 15px line height): card titles and selected navigation labels.
- **Label** (`label`, 12px/500, 15px line height): control titles, button labels, badge text, and compact values.
- **Body** (`body`, 12px/400, 16px line height): descriptions, helper copy, and inline status text; wrap within the 408px content column.
- **Endpoint** (`endpoint`, 12px/500, 15px line height, monospace, `tnum`): loopback API host and port values only.

### Named Rules

- **The Quiet Hierarchy Rule.** The page title leads at 20/650; the brand title stays at 17/650; control labels never exceed 13/600. Do not introduce display type into the settings interface.
- **The Tabular Instrument Rule.** Every live number, percentage, FPS value, typing count, and endpoint uses tabular numerals; proportional figures are for prose only.
- **The Measured Copy Rule.** Body copy stays on the 12/400, 16px line-height style and wraps to the 408px content column; do not compress translations into clipped single-line labels.

## Layout

The settings window is a fixed 640×700 desktop instrument with 18px outer padding and 12px gaps. A 184px sidebar holds four navigation items and a bottom-pinned summary; the remaining 408px is the content column. The 46px header and the bottom action bar stay fixed while the page body scrolls.

Cards sit in a 12px vertical stack, with 16px internal padding and a 10px internal gap. The derived card inner width is 376px—640 minus 36 outer padding, 184 sidebar, 12 column gap, and 32 card padding—and every slider and full-width action fills it. Model choices form a 3+2 grid with 6px gaps; language choices form two rows of three with 56px options; row actions are 44px inside 48px list rows.

There are no responsive breakpoints. The frame does not resize, the sidebar does not collapse, and type does not shrink; long content scrolls inside the right column. English navigation can use a short label (`Appearance`) while the page title keeps the full `Appearance & Models` wording so no navigation label is shown with an ellipsis.

### Named Rules

- **The 376 Rule.** Every slider and full-width action fills the card inner width of 376px, derived from the 640px window, 184px sidebar, 18px outer padding, 12px gap, and 16px card padding; never leave a narrow orphan track.
- **The 44 Target Rule.** Every interactive surface is at least 44px tall: navigation items, buttons, sliders, model options, and list actions; language options are 56px and toggle rows are at least 46px.
- **The Fixed Frame Rule.** The settings window stays 640×700 with a fixed sidebar and footer; only the right-hand page body scrolls. Do not introduce responsive breakpoints or collapse the sidebar.

## Elevation & Depth

Cards and sidebar are flat tonal layers: a `surface-light`/`surface-dark` fill on the `canvas-light`/`canvas-dark` background with a single 1px `border-light`/`border-dark` hairline. Never combine a card border with a wide soft shadow; the border is the elevation.

Offset shadows are reserved for hardware that floats above content. The Movement Mode hint is a 32px pill with a 4px y-offset and 12px blur; slider and switch knobs use a 1px y-offset and 2px blur. There are no zero-offset colored halos, glass blur, or decorative elevation elsewhere.

**Shadow Vocabulary**

- **Floating hint — light:** `0 4px 12px oklch(20% 0.02 265 / 7%)` on `surface-light`.
- **Floating hint — dark:** `0 4px 12px oklch(0% 0 0 / 28%)` on `surface-dark`.
- **Knob hardware — light:** `0 1px 2px oklch(20% 0.02 265 / 30%)`.
- **Knob hardware — dark:** `0 1px 2px oklch(0% 0 0 / 30%)`.
- **Cards and sidebar:** none; use 1px borders.

### Named Rules

- **The Border-First Rule.** Cards and sidebar are defined by a 1px `border-light`/`border-dark` hairline and tonal fill; never add card drop shadows.
- **The Floating-Only Shadow Rule.** Only the Movement Mode hint and knob hardware carry offset shadows; no zero-offset colored halos, glass blur, or decorative elevation anywhere else.

## Shapes

Corners are soft but restrained: 16px for cards and sidebar, 12px for the summary panel and movement hint, 10px for compact controls, 11px for action buttons, 13px for pill badges, and 2px for slider tracks. Knobs and status dots are true circles; panels are never fully rounded.

Pending authorization uses a 1.5px accent border rather than a different radius. Focus rings are 2px with a 2px offset and follow the element radius. Selected navigation uses a full rounded rose wash, a 6px dot, and heavier text; one-sided accent stripes and underlines are forbidden.

### Named Rules

- **The Soft Corner Rule.** Use 16px for cards, 12px for summary/hint panels, 10-11px for controls, and 13px for badges; never turn panels into pills or controls into sharp rectangles.
- **The Full-Tint Selection Rule.** Selection is a full rounded tint plus a 6px accent dot and heavier text; never use a one-sided bar or underline.

## Components

### Buttons

Desktop-native, quiet, and tactile. Four tones exist: Primary (`primary` fill, white text), Secondary (`control-light`/`control-dark` fill, `text-*` ink), Quiet Danger (`control-*` fill, `error-*` ink), and Danger Confirmation (`danger` fill, white text). Action buttons are 44px tall with an 11px radius; compact row/API/model buttons are 44px tall with a 10px radius and 14px horizontal padding. Primary hover and press step down through `primary-hover` and `primary-press`; secondary and danger hover use a 10%/14% accent tint and press 16%/22%; focus rings are 2px `accent-*` at 2px offset. Disabled controls retain geometry and reduce contrast.

### Navigation

Sidebar navigation is a vertical 4px-gap stack of 44px tabs with 10px horizontal padding and a 9px dot gap. The selected tab uses `accent-tint-*`, `text-*` ink, a 6px accent dot, and 12/600 type; inactive tabs use muted ink and 12/500 type. Tabs are keyboard-focusable with a 2px accent ring and immediately commit their page change so the outgoing page never ghosts behind the next.

### Toggle Switch

The entire 46px-minimum row is the hit target, with a 14px gap between copy and hardware. The switch is a 38×22px track with an 11px radius and an 18px knob inset by 2px. On state uses `accent-light`/`accent-dark`; off state uses `control-off-*`. The knob carries the 1px/2px hardware shadow and uses the Rune `motion::SNAPPY` spring (0.5s, bounce 0.15) for the state change. Title text is 12/500; description is 12/400 at 16px line height; focus ring is 2px with 10px radius.

### Slider

Sliders fill the 376px card inner width and provide a 44px hit target around a 4px track with a 2px radius. The active fill is `accent-light`/`accent-dark`; the track is `control-light`/`control-dark`; the 18px knob uses the 0.5px `edge-*` hairline and the knob hardware shadow. Labels are 12/500; values are right-aligned 12/500 tabular numerals. Focus uses a 2px accent ring at 2px offset with a 6px radius.

### Cards

Cards are flat surfaces: `surface-*` fill, 1px `border-*` hairline, 16px padding, 10px internal gap, 16px radius, and no shadow. Card section titles use 12/600 muted ink; helper copy uses 12/400 at 16px line height. Cards stack with a 12px gap.

### Language Selector

Language choices are two rows of three 56px options with a 10px radius and 6px gaps. The primary line is the native language name at 13/600; the secondary line is the current-UI-language name at 12/500. Selected options use `primary` with white text and a 92%-alpha white secondary line; unselected options use the control fill and muted ink.

### Status and Feedback

State badges are 26px pills with a 13px radius, `accent-tint-*` fill, 6px accent dot, and `text-*` ink. Inline status text uses `success-*` for success and `error-*` for errors; neutral hints remain muted. The update check button is disabled and relabelled while checking. A pending third-party authorization appears first on the System page in a card with a 1.5px accent border. Destructive actions stay quiet until the explicit confirmation state.

### Movement Hint

The signature floating surface appears over the cat in Movement Mode. It is a 32px pill with a 12px radius, 12px horizontal padding, 8px gap, accent dot, `surface-*` fill, no border, and the floating-hint shadow. The primary label (Drag Cat) uses 12/500 `text-*`; the state label (Movement Mode On) uses 12/500 muted ink.

### Metrics

Typing statistics use two equal columns with a 28px gap. Each metric pairs a 20/650 tabular figure with a 12/500 muted label (This Session / Total Input). Only counts are shown; supporting privacy copy stays on 12/400 body text.

## Do's and Don'ts

### Do:

- **Do** use `primary}` for any filled surface carrying white text; it maintains at least 4.5:1 contrast in both themes.
- **Do** keep cards and the sidebar border-only (1px `border-light}`/`border-dark}`) and use tonal fills for hierarchy.
- **Do** keep every interactive target at least 44px high: 56px for language options and 46px for toggle rows.
- **Do** fill the 376px card inner width with sliders and full-width actions; never leave a narrow orphan track.
- **Do** stack long import status copy below a full-width button so English, Japanese, Korean, and Chinese all wrap cleanly.
- **Do** use `Appearance` as the English sidebar label and `Appearance & Models` as the page title; keep navigation labels free of ellipses.
- **Do** commit sidebar page changes instantly (`tx.instant()`), keeping spring motion only for toggle movement.
- **Do** localize dynamic status prefixes in all five supported languages; never fall back to English for Traditional Chinese, Japanese, or Korean.
- **Do** reserve offset shadows for the Movement Mode hint (4px y, 12px blur) and knob hardware (1px y, 2px blur).

### Don't:

- **Don't** put white text on `accent-light}` or `accent-dark}`; they are non-text indicators only.
- **Don't** add shadows to cards or the sidebar; use the hairline border tokens only.
- **Don't** use one-sided accent bars, decorative gradients, glass blur, or emoji icons.
- **Don't** animate page transitions or mount sequences; only state changes may move.
- **Don't** reintroduce redundant header/sidebar labels or equal-weight Quit/Done actions.
- **Don't** shrink row actions below 44px even in dense model or API lists.
- **Don't** show raw English-only fallback for dynamic errors; use the shared localized status helper.
- **Don't** let English sidebar labels truncate; shorten the navigation label instead of adding ellipses.
- **Don't** place long multilingual helper text in a narrow side column beside a button.
