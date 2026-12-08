# SolidWorks to Isolith keymap parity

**Generated from `docs/keymap-parity.json` by `scripts/generate-keymap-parity.py`. Do not hand-edit.**

Isolith's command registry resolves every menu item, toolbar button, shortcut and CLI call to one token path. This is the map from the sixty most-used SolidWorks commands and gestures to that registry. It copies workflows and keymaps, never pixel layout (decision #24); every affordance carries a prior-art and trade-dress note, and anything encumbered ships behind a default-off setting.

## Mapped now (42)

| SolidWorks command | SolidWorks gesture | Isolith command | Note |
| --- | --- | --- | --- |
| Command search / shortcut bar (S key) | S key opens the shortcut bar and command search | search |  |
| Zoom to Fit (F) | F key frames the model to fit | view view:frame |  |
| Zoom Out / Zoom In (Z / Shift+Z) | Z zooms out, Shift+Z zooms in | view view:zoom |  |
| Rebuild (Ctrl+B) | Ctrl+B rebuilds the model | feat feat:recompute |  |
| Force Rebuild (Ctrl+Q) | Ctrl+Q force-rebuilds | feat feat:recompute | Isolith has one recompute command; force vs ordinary rebuild is not yet a separate feature. |
| Undo (Ctrl+Z) | Ctrl+Z undoes the last step | undo |  |
| Redo (Ctrl+Y) | Ctrl+Y redoes | redo |  |
| Save (Ctrl+S) | Ctrl+S saves the document | save | The workbench save lane is honest-pending for some writers (interchange save: step/cgr/3dxml); the save expression exists today. |
| Open (Ctrl+O) | Ctrl+O opens a model | load load:step | The doc panel's open surface owns Ctrl+O; the preset keeps the shipped shortcut to avoid stealing a panel-owned key. |
| New document (Ctrl+N) | Ctrl+N starts a new part/assembly/drawing | editor editor:open |  |
| Sketch a line (L) | L draws a line in the active sketch | sk sk:line |  |
| Smart Dimension (D) | D dimensions the selection | sk sk:constrain | The sketch constrain surface names dimension types explicitly (length / distance are the driven-dimension pair); the smart-dimension gesture arrives with the input-spacebar-accept / dimension workflow. |
| Extrude (feature) | Boss/Base Extrude from a sketch profile | feat feat:extrude |  |
| Revolve (feature) | Revolved Boss/Base from a meridian profile | feat feat:revolve |  |
| Measure (M) | M measures distance/angle/radius between entities | measure measure surface | The measure surface lives in the viewport (UI-C5): plain M toggles it, matching SolidWorks muscle memory. The registry token is the UI-C5 measure seam; not a CLI command yet. |
| Mates (assembly) | Mates / SmartMates assemble components | assem assem:mate-add | Isolith mates are solver-backed (coincident, on-plane, plane-distance, parallel); SmartMates finder semantics are a later assembly workflow. |
| Solve sketch / rebuild assembly | Rebuild after an edit (Ctrl+Q / Ctrl+B) | sk sk:solve |  |
| Zoom to area (G) | G opens a magnifying-glass zoom-to-area | view view:zoom | Isolith zoom is camera-distance scaling; the magnifying-glass widget itself is a SolidWorks-trade-dress surface and is NOT copied (decision #24). |
| Pan (Ctrl+MMB / Shift+MMB drag) | Holding Ctrl or Shift while dragging middle button pans | view view:pan | Isolith pans on middle-drag / Ctrl+Shift+primary-drag; the pointer language is already the CAD-standard viewport gestures. |
| Rotate / orbit (MMB drag) | Middle-button drag rotates the model | view view:orbit | Isolith orbits on primary drag / view:orbit; SolidWorks rotates on middle-drag. The viewport keeps Isolith's pointer language; the orbit command token is the shared seam. |
| Select / pick (click) | Click selects an entity | view view:pick |  |
| Properties / mass properties | Tools > Mass Properties / Inspect panel | props | props prints volume, bbox, features, sketch stats and the variable set; the full mass-properties blade (centroid, inertia) is the register's mass-properties capability. |
| Export STEP | File > Save As STEP | export export:step |  |
| Sketch a rectangle (R) | R draws a rectangle in the sketch | sk sk:line (closed loop) | Isolith's sketch tools are point/line/polyline/rectangle/circle; the rectangle tool exists in the viewport (UI-B6) even though the CLI lane expresses it as closed-loop lines. |
| Sketch a circle (C) | C draws a circle in the sketch | sk sketch circle tool | The circle tool exists in the viewport sketch surface (UI-B6); the CLI lane is point/line/constrain today. |
| Solve / recompute all | Ctrl+Q rebuilds all features | feat feat:recompute |  |
| Drawing: new drawing | File > New > Drawing | drafting drafting sheet surface | The drafting surface (UI-F1 sheet panel) exists in the shell; an explicit drawing-view placement command is the drafting lane's next step. |
| Standard views (Ctrl+1..7 / spacebar view selector) | Orientation selector presents front/back/top/bottom/left/right/isometric | view view:frame (fit); nav cube as live indicator | Standard named views (front/top/...) are a later view-orientation capability; the orientation cube tracks the camera today (UI-E6). The cube's click-to-align interaction ships DEFAULT OFF behind nav_cube_click_to_align while the patent term runs. |
| Assembly: insert component | Insert component into an assembly | assem assem:open | assem:open loads the committed three-part fixture; generic component insertion is the assembly lane's next step. |
| Assembly: move / rotate component | Drag component while an assembly edit tool is active | assem assem:solve | Live solve repositions instances from the mate set; free drag placement is a later assembly-input step. |
| PDM: open revision | Open a vault revision | open-pdm |  |
| PDM: save revision | Save a new vault revision with a summary | save-pdm |  |
| Load CGR / 3DXML / STEP | Open an interchange file | load load:cgr / load:3dxml / load:step |  |
| Journal / operation log | Review the recorded operation history | journal |  |
| Design tree / feature tree | Left panel tree of features and bodies | tree model tree surface | The shell's model-tree panel is the Isolith equivalent; it is not a copy of SolidWorks' FeatureManager layout. |
| PropertyManager / right-hand panel | Right-hand property panel per selection | props properties surface | Isolith's properties panel is its own layout; it does not copy SolidWorks' PropertyManager appearance. |
| Right-click context menu / radial | Right-click opens a context menu of constraints | sk context constraint menu | The sketch viewport has a right-click constraint menu (UV Co Len Rm); the radial/wheel STYLING is a later cosmetic and is not the shipped interaction. |
| Snap toggle (F8) | F8 turns sketch snapping on/off | sk sk:snap | The snap toggle (F8) exists in the sketch surface (input-snap-inference contract). |
| Escape semantics | Escape cancels one step, leaves the tool, leaves sketch mode | sk sketch escape ladder | Measured consistent escape semantics already exist (input-escape-semantics contract). |
| Sketch: fully define sketch | Fully constrain the sketch | sk sk:solve | sk:solve reports degrees of freedom and residual; an automated fully-define command is a later sketcher workflow. |
| Help (F1) | F1 opens help | help |  |
| Command palette / type-ahead | Palette search over every command | search search (type-ahead) | search narrows the whole reachable command set to what matches; the S-key shortcut bar is the SolidWorks-flavoured path to the same command search. |

## Named gaps (21)

Isolith does not have a command for these yet. Every gap is stated, never hidden, so it can be planned around.

| SolidWorks command | SolidWorks gesture | Why it is a gap |
| --- | --- | --- |
| Fillet (feature) | Fillet rounds an edge | No fillet feature command is registered yet. Fillet/chamfer/shell/draft/patterns sit on the feature-lane build; named here so the gap is visible, never hidden. |
| Chamfer (feature) | Chamfer bevels an edge | No chamfer feature command registered yet (feature-lane build). |
| Shell (feature) | Shell hollows a body | No shell feature command registered yet (feature-lane build). |
| Sweep / Loft (features) | Sweep along a path; loft through profiles | No sweep/loft feature commands registered yet (feature-lane build). |
| Linear / circular pattern | Pattern features in rows/rings | No pattern commands registered yet (feature-lane build). |
| Mirror feature / body | Mirror across a plane | No mirror feature command registered yet (feature-lane build). |
| Cut-Extrude | Cut removes a closed profile | Isolith extrude is boss-only today; cut and region-pick are the input-cut-region contract (planned). |
| Sheet metal (flange/hem/base) | Sheet-metal features | Sheet metal is a planned parity capability (register row), no command yet. |
| Configuration / design tables | Variant states over the feature tree | Configurations / design tables are a planned parity capability. |
| Interference / clash detection | Tools > Interference Detection | Interference/clash is building in the register (interference-clash row); no CLI token yet. |
| Exploded view | Insert > Exploded View | Exploded views are building in the register (exploded-views row); no CLI token yet. |
| Drawing: projected / section / detail views | Drawing view placement | Drafting view placement is the drafting lane's next step over the sheet surface. |
| Drawing: smart dimension / annotations | Dimension and annotate the drawing | The drafting annotate seam (UI-F) hosts placement legality today; dimension/annotation commands are the drafting lane's next step. |
| Bill of materials / balloons | BOM table over the drawing | No BOM command registered yet. |
| Accept / confirm active tool (Spacebar) | Spacebar accepts the active tool | input-spacebar-accept requires an active-tool model plus a confirm affordance; neither exists in EditorSession yet (planned). |
| Sketch: offset entities / convert entities | Offset or convert existing geometry into the sketch | No offset/convert sketch commands registered yet. |
| Sketch: trim / extend | Trim or extend sketch entities | No trim/extend sketch commands registered yet. |
| Sketch: mirrored entities / construction geometry | Mirror or make construction lines | No mirror/construction sketch commands registered yet. |
| Copy / cut / paste | Clipboard over the selection | No clipboard commands in the registry (the editor is undo/journal driven). |
| Delete / suppress feature | Remove or suppress a feature | No delete/suppress feature commands registered yet (feature-lane build). |
| Import PMI / 3D annotations | Read semantic PMI from a model | PMI import is a register capability (planned); no CLI token yet. |

## Prior art and trade dress

Per decision #24, workflows and keymaps are copied, pixel layout is never. The registry validation below resolves every mapped token through the command registry's generated help index.

| Affordance | Default | Rationale |
| --- | --- | --- |
| Orientation-cube click/drag-to-align | `DEFAULT OFF` `nav_cube_click_to_align` | The click face/edge/corner to align and drag-with-snap interaction reads on Autodesk US7782319B2 while in force; UI-E6 ships it behind this default-off setting and the cube stays a live indicator only. |
| Magnifying-glass zoom-to-area widget | `on` `none` | SolidWorks' magnifying-glass tool presentation is trade dress; Isolith maps zoom-to-area to plain view:zoom and never copies the glass widget, so it is not encumbered. |
| FeatureManager tree layout | `on` `none` | A model-tree panel is a functional pattern; the FeatureManager's specific layout/icons are trade dress that Isolith does not copy (decision #24). |
| PropertyManager panel layout | `on` `none` | A properties panel is functional; the PropertyManager's design is SolidWorks trade dress that Isolith does not copy (decision #24). |
| S-key shortcut-bar pixel layout | `on` `none` | Isolith binds the S key to its own command search surface; the shortcut-bar pixel layout is trade dress that is not copied (decision #24). |
| Radial context wheel styling | `on` `none` | The right-click context menu is functional; radial-wheel styling is cosmetic that Isolith does not copy until a later polish card (UI-B6), so not encumbered. |
| PropertyManager-adjacent feature dialogs | `on` `none` | Isolith feature creation rides its own panel seam; no SolidWorks dialog layout is reproduced (decision #24). |

## Registry validation

- mapped rows: 42; gaps: 21
- registry dispatch tokens consulted: 17
- tokens marked as app surfaces: drafting, measure, tree
