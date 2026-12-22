# Settings: every page, card and row
Made by `python3 -I settings/inventory.py` from the schema and the mods' manifests; do not edit by hand. The brief is
`docs/ux/settings-rework.md`. Rows stand in the order Settings shows them.

35 pages, 619 rows: 358 plain, 261 Advanced.

| group | page | id | cards | plain | Advanced |
|---|---|---|---|---|---|
| Look | Appearance | `appearance` | 6 | 28 | 19 |
| Look | Effects | `effects` | 7 | 29 | 34 |
| Look | Fonts | `fonts` | 3 | 7 | 4 |
| Look | Motion | `motion` | 5 | 16 | 33 |
| Shell | Bars and layout | `layout` | 8 | 27 | 21 |
| Shell | Island | `island` | 3 | 6 | 12 |
| Shell | Quick settings | `quick` | 3 | 7 | 13 |
| Shell | Sidebars | `sidebar` | 5 | 14 | 19 |
| Shell | Dock | `dock` | 1 | 6 | 2 |
| Shell | Desktop | `desktop` | 1 | 7 | 3 |
| Shell | Launcher | `launcher` | 2 | 8 | 3 |
| Shell | Notifications and sounds | `notifications` | 3 | 8 | 3 |
| System | Windows and apps | `windows` | 6 | 23 | 3 |
| System | Power and screen | `power` | 4 | 18 | 0 |
| System | Accessibility | `accessibility` | 1 | 5 | 0 |
| System | Keys | `keys` | 1 | 12 | 10 |
| Mods | AI | `mods.ai` | 1 | 9 | 5 |
| Mods | Anki | `mods.anki` | 1 | 11 | 8 |
| Mods | Automations | `mods.automations` | 1 | 3 | 3 |
| Mods | Calendar | `mods.calendar` | 1 | 5 | 3 |
| Mods | Easter eggs | `mods.easter-eggs` | 1 | 1 | 0 |
| Mods | Handwriting | `mods.handwriting` | 1 | 7 | 0 |
| Mods | Health | `mods.health` | 1 | 12 | 9 |
| Mods | Lyrics | `mods.lyrics` | 1 | 2 | 1 |
| Mods | Pointer effects | `mods.pointer` | 1 | 1 | 0 |
| Mods | Screen time | `mods.screentime` | 1 | 6 | 1 |
| Mods | Sessions | `mods.sessions` | 1 | 3 | 3 |
| Mods | System monitor | `mods.sysmon` | 1 | 6 | 10 |
| Mods | Tasks | `mods.tasks` | 1 | 4 | 0 |
| Mods | Terminal | `mods.terminal` | 1 | 15 | 8 |
| Mods | Timer | `mods.timer` | 1 | 10 | 1 |
| Mods | Voice | `mods.voice` | 1 | 15 | 12 |
| Mods | Wallpaper | `mods.wallpaper` | 1 | 8 | 5 |
| Mods | Weather | `mods.weather` | 1 | 5 | 2 |
| Mods | Web dock | `mods.webdock` | 1 | 14 | 11 |

## Look

### Appearance (`appearance`)

| card | row | key | |
|---|---|---|---|
| **Colours** | Style | `theme.style` |  |
|  | Look | `theme.look` |  |
|  | Palette | `theme.colors.palette` |  |
|  | Light or dark | `theme.colors.scheme` |  |
|  | Wallpaper colours | `theme.colors.extraction` |  |
|  | Text colour | `theme.colors.ink` |  |
|  | Your text colour | `theme.colors.ink_custom` |  |
|  | Fill of bars and cards | `theme.colors.chrome_fill` |  |
|  | App icons | `theme.colors.app_icons` |  |
|  | Colours on the controls | `theme.colors.controls` |  |
|  | Contrast | `theme.colors.contrast` |  |
|  | Pure black (OLED) | `theme.colors.oled` |  |
|  | Seasonal tint (旬) | `theme.colors.season` | Advanced |
| **Shape** | Block style | `theme.chrome` |  |
|  | Corners | `theme.shape.corners` |  |
|  | Corner radius | `theme.shape.radius` |  |
|  | Surface edge | `theme.edge` |  |
|  | Cards join their bar | `theme.join` |  |
|  | Frame outline | `theme.frame_outline` |  |
|  | Screen corners follow the radius | `theme.shape.screen_corners_follow` | Advanced |
|  | Screen corners | `theme.shape.screen_corners` | Advanced |
|  | Frame corners | `theme.shape.radius_frame` | Advanced |
|  | Merging corners | `theme.shape.radius_joins` | Advanced |
|  | Desktop widget corners | `theme.shape.radius_widgets` | Advanced |
|  | Dock corners | `theme.shape.radius_dock` | Advanced |
|  | Squircle curve | `theme.shape.squircle` | Advanced |
|  | Corner shape | `theme.join_corner` | Advanced |
|  | Outline ink | `theme.outline_ink` | Advanced |
| **Surfaces and shadows** | Surfaces | `theme.material.kind` |  |
|  | Opacity | `theme.material.opacity` |  |
|  | Background blur | `theme.material.blur` |  |
|  | Shadows | `theme.material.shadow` |  |
|  | Shadow direction | `theme.material.shadow_angle` | Advanced |
|  | Shadows follow the light | `theme.material.shadow_follow` | Advanced |
|  | Elevation | `theme.material.elevation` |  |
|  | Frame and panel shadows | `theme.material.sheet_shadow` | Advanced |
|  | Elevation strength | `theme.material.elevation_strength` | Advanced |
|  | Elevation follows the pointer | `theme.material.elevation_pointer` | Advanced |
|  | Scroll edges | `theme.material.scroll_edges` | Advanced |
| **Controls and density** | Sliders | `theme.slider` |  |
|  | Switches | `theme.toggle` |  |
|  | Density | `theme.density` |  |
| **Title bars on cards** | Title bar buttons | `title_bar.buttons` |  |
|  | Close button | `title_bar.close` | Advanced |
|  | Maximize button | `title_bar.maximize` | Advanced |
|  | Minimize button | `title_bar.minimize` | Advanced |
| **Lock screen** | Lock screen | `lock.face` |  |

### Effects (`effects`)

| card | row | key | |
|---|---|---|---|
| **Texture** | Material | `theme.texture.kind` |  |
|  | Where | `theme.texture.scope` |  |
|  | Terminals too | `theme.texture.terminals` |  |
|  | Strength | `theme.texture.strength` |  |
|  | Depth | `theme.texture.depth` | Advanced |
|  | Relief shadows | `theme.texture.shadows` | Advanced |
|  | Scale | `theme.texture.scale` | Advanced |
|  | Wrinkles | `theme.texture.wrinkles` | Advanced |
|  | Cracks | `theme.texture.cracks` | Advanced |
|  | Crack pattern | `theme.texture.crack_style` | Advanced |
|  | Ink and colour | `theme.texture.tint` | Advanced |
|  | Texture over text | `theme.texture.text` | Advanced |
|  | Texture over controls | `theme.texture.controls` | Advanced |
|  | Sheet | `theme.texture.sheet` | Advanced |
|  | Own material for the wallpaper | `theme.texture.wallpaper.own` | Advanced |
|  | Wallpaper material | `theme.texture.wallpaper.kind` | Advanced |
|  | Wallpaper strength | `theme.texture.wallpaper.strength` | Advanced |
|  | Wallpaper scale | `theme.texture.wallpaper.scale` | Advanced |
|  | Wallpaper wrinkles | `theme.texture.wallpaper.wrinkles` | Advanced |
|  | Wallpaper cracks | `theme.texture.wallpaper.cracks` | Advanced |
| **Light** | Light | `theme.light.mode` |  |
|  | Direction | `theme.light.angle` |  |
|  | Height | `theme.light.elevation` |  |
|  | Beam width | `theme.light.beam` | Advanced |
|  | Monitors it reaches | `theme.light.outputs` | Advanced |
|  | Light colour | `theme.light.color` |  |
|  | Your light colour | `theme.light.color_custom` |  |
| **Hand-drawn lines** | Outline | `theme.pen.line` |  |
|  | Pen pressure | `theme.pen.pressure` |  |
|  | Skips | `theme.pen.breaks` |  |
|  | Ink flow | `theme.pen.fade` |  |
|  | Hand | `theme.pen.wobble` |  |
|  | Text: pen pressure | `theme.pen.text_pressure` | Advanced |
|  | Text: skips | `theme.pen.text_breaks` | Advanced |
|  | Text: ink flow | `theme.pen.text_fade` | Advanced |
|  | Text: hand | `theme.pen.text_wobble` | Advanced |
| **Gradient** | Gradient | `theme.colors.gradient.on` |  |
|  | Gradient colours | `theme.colors.gradient.colours` |  |
|  | Pattern | `theme.colors.gradient.pattern` |  |
|  | Angle from the wallpaper | `theme.colors.gradient.auto_angle` | Advanced |
|  | Angle | `theme.colors.gradient.angle` |  |
|  | Range of tones | `theme.colors.gradient.spread` | Advanced |
|  | Softness | `theme.colors.gradient.softness` | Advanced |
|  | Pool size | `theme.colors.gradient.size` | Advanced |
|  | Across all screens | `theme.colors.gradient.span_outputs` | Advanced |
| **Colour flow** | Colour flow | `theme.colors.flow.on` |  |
|  | Runs | `theme.colors.flow.when` |  |
|  | Pattern | `theme.colors.flow.pattern` |  |
|  | Colours | `theme.colors.flow.colours` |  |
|  | Gradient | `theme.colors.flow.gradient` | Advanced |
|  | Frame outline | `theme.colors.flow.outline` | Advanced |
|  | Glow | `theme.colors.flow.glow` | Advanced |
|  | Speed | `theme.colors.flow.speed` |  |
| **Colours from what plays** | Dynamic Media Color | `theme.colors.media.follow` |  |
|  | Apps follow too | `theme.colors.media.apps` |  |
|  | Light or dark | `theme.colors.media.tone` |  |
|  | Change of colour | `theme.colors.media.blend` | Advanced |
|  | Length of the change | `theme.colors.media.blend_ms` | Advanced |
|  | Now Playing card | `theme.colors.media.card` | Advanced |
| **Wallpaper colour grade** | Wallpaper Color Grade | `theme.colors.wallpaper_grade.enabled` |  |
|  | How it recolours | `theme.colors.wallpaper_grade.mode` |  |
|  | Strength | `theme.colors.wallpaper_grade.strength` |  |
|  | Follow the theme's brightness | `theme.colors.wallpaper_grade.lightness` | Advanced |

### Fonts (`fonts`)

| card | row | key | |
|---|---|---|---|
| **Typography** | Font family | `theme.typography.family` |  |
|  | Japanese font family | `theme.typography.family_jp` | Advanced |
|  | Monospaced font | `theme.typography.mono` |  |
|  | Text scale | `theme.typography.scale` |  |
| **Font mix** | Font mix | `theme.typography.mix.preset` |  |
|  | How many fonts | `theme.typography.mix.count` | Advanced |
|  | Fonts to mix | `theme.typography.mix.fonts` |  |
| **Text effects** | Text effect | `theme.typography.fx.effect` |  |
|  | Fresh text | `theme.typography.fx.spawn` |  |
|  | Applies to | `theme.typography.fx.scope` | Advanced |
|  | Speed of fresh text | `theme.typography.fx.spawn_speed` | Advanced |

### Motion (`motion`)

| card | row | key | |
|---|---|---|---|
| **Profiles** | Motion profile | `theme.motion.profile` |  |
|  | Animation speed | `theme.motion.speed` |  |
|  | Blend colour changes | `theme.motion.blend_colors` |  |
|  | A bar changes its edge | `theme.motion.layout_move` |  |
| **Animation style** | Opens with | `theme.motion.form.open` |  |
|  | Closes with | `theme.motion.form.close` |  |
|  | Island follows the default | `theme.motion.form.island.follow` |  |
|  | Island opens with | `theme.motion.form.island.open` |  |
|  | Island closes with | `theme.motion.form.island.close` |  |
|  | Opens with | `theme.motion.form.panel.open` | Advanced |
|  | Closes with | `theme.motion.form.panel.close` | Advanced |
|  | Opens with | `theme.motion.form.peek.open` | Advanced |
|  | Closes with | `theme.motion.form.peek.close` | Advanced |
|  | Opens with | `theme.motion.form.launcher.open` | Advanced |
|  | Closes with | `theme.motion.form.launcher.close` | Advanced |
|  | Opens with | `theme.motion.form.centre.open` | Advanced |
|  | Closes with | `theme.motion.form.centre.close` | Advanced |
|  | Opens with | `theme.motion.form.toast.open` | Advanced |
|  | Closes with | `theme.motion.form.toast.close` | Advanced |
|  | Opens with | `theme.motion.form.sidebar.open` | Advanced |
|  | Closes with | `theme.motion.form.sidebar.close` | Advanced |
|  | Opens with | `theme.motion.form.dock.open` | Advanced |
|  | Closes with | `theme.motion.form.dock.close` | Advanced |
|  | Opens with | `theme.motion.form.bar.open` | Advanced |
|  | Closes with | `theme.motion.form.bar.close` | Advanced |
|  | Opens with | `theme.motion.form.osd.open` | Advanced |
|  | Closes with | `theme.motion.form.osd.close` | Advanced |
|  | Opens with | `theme.motion.form.menu.open` | Advanced |
|  | Closes with | `theme.motion.form.menu.close` | Advanced |
|  | Opens with | `theme.motion.form.dialog.open` | Advanced |
|  | Closes with | `theme.motion.form.dialog.close` | Advanced |
|  | Windows open with | `theme.motion.form.window.open` |  |
|  | Windows close with | `theme.motion.form.window.close` |  |
| **Timing** | Timing preset | `theme.motion.timing.preset` |  |
|  | Opening | `theme.motion.timing.open` | Advanced |
|  | Closing | `theme.motion.timing.close` | Advanced |
|  | Quick moves | `theme.motion.timing.fast` | Advanced |
|  | Fades | `theme.motion.timing.effects` | Advanced |
|  | Opening duration | `theme.motion.timing.open_ms` | Advanced |
|  | Closing duration | `theme.motion.timing.close_ms` | Advanced |
|  | Quick move duration | `theme.motion.timing.fast_ms` | Advanced |
|  | Fade duration | `theme.motion.timing.effects_ms` | Advanced |
| **Choreography** | Content | `theme.motion.content` |  |
|  | Cascade step | `theme.motion.stagger_ms` | Advanced |
|  | Squash and stretch | `theme.motion.squash` | Advanced |
|  | Jelly | `theme.motion.jelly` |  |
|  | Shadow while moving | `theme.motion.shadow` | Advanced |
| **Windows** | Windows follow the shell's motion | `theme.window_animations` |  |
|  | Shell animations on windows (niri) | `theme.motion.windows` |  |

## Shell

### Bars and layout (`layout`)

| card | row | key | |
|---|---|---|---|
| **Top edge** | Bar | `edges.top.bar` |  |
|  | Visibility | `edges.top.visibility` |  |
|  | Keep space | `edges.top.reserve` | Advanced |
|  | Draw mode | `edges.top.draw` | Advanced |
|  | Start | `edges.top.start` |  |
|  | Centre | `edges.top.center` |  |
|  | End | `edges.top.end` |  |
| **Bottom edge** | Bar | `edges.bottom.bar` |  |
|  | Visibility | `edges.bottom.visibility` |  |
|  | Keep space | `edges.bottom.reserve` | Advanced |
|  | Draw mode | `edges.bottom.draw` | Advanced |
|  | Start | `edges.bottom.start` |  |
|  | Centre | `edges.bottom.center` |  |
|  | End | `edges.bottom.end` |  |
| **Left edge** | Bar | `edges.left.bar` |  |
|  | Visibility | `edges.left.visibility` |  |
|  | Keep space | `edges.left.reserve` | Advanced |
|  | Draw mode | `edges.left.draw` | Advanced |
|  | Start | `edges.left.start` |  |
|  | Centre | `edges.left.center` |  |
|  | End | `edges.left.end` |  |
| **Right edge** | Bar | `edges.right.bar` |  |
|  | Visibility | `edges.right.visibility` |  |
|  | Keep space | `edges.right.reserve` | Advanced |
|  | Draw mode | `edges.right.draw` | Advanced |
|  | Start | `edges.right.start` |  |
|  | Centre | `edges.right.center` |  |
|  | End | `edges.right.end` |  |
| **All edges** | Bar height | `bar.height` |  |
|  | Draw mode | `layout.draw` |  |
|  | Reveal delay | `layout.reveal_delay` | Advanced |
| **Frame** | Screen frame | `layout.frame.enabled` |  |
|  | Frame thickness | `layout.frame.thickness` |  |
|  | Windows keep clear of the frame | `layout.frame.reserve` | Advanced |
| **Cards and hover** | Cards open | `bar.popups` |  |
|  | On hover | `bar.hover` |  |
|  | Modules that open the other way | `bar.popups_other` | Advanced |
|  | Cards follow the pointer | `bar.popups_follow` | Advanced |
|  | Card height at most | `bar.card_max_height` | Advanced |
|  | Card width at most | `bar.card_max_width` | Advanced |
|  | Large card width | `bar.card_large_width` | Advanced |
|  | Large card height | `bar.card_large_height` | Advanced |
|  | Modules that open large | `bar.popups_large` | Advanced |
|  | Keep a closed card ready | `bar.card_keep_loaded` | Advanced |
|  | Modules that show their preview on hover | `bar.hover_preview` | Advanced |
|  | Modules that open their card on hover | `bar.hover_card` | Advanced |
|  | Modules that open their menu on hover | `bar.hover_menu` | Advanced |
| **Groups** | Groups | `layout.groups` |  |

### Island (`island`)

| card | row | key | |
|---|---|---|---|
| **Faces** | Faces | `island.main.faces` |  |
|  | Default face | `island.main.default` |  |
|  | Transient duration | `island.main.ttl` | Advanced |
|  | System events | `island.main.system_events` |  |
|  | Draw mode | `island.main.draw` | Advanced |
|  | Covers from the web | `media.fetch_covers` | Advanced |
| **Clock and calendar** | First day of the week | `clock.week_start` |  |
|  | Week numbers | `clock.week_numbers` |  |
|  | Ambient time | `clock.ambient` |  |
|  | Ambient line width | `clock.ambient_width` | Advanced |
| **Clicks and scrolls** | Left click | `island.main.input.left` | Advanced |
|  | Right click | `island.main.input.right` | Advanced |
|  | Middle click | `island.main.input.middle` | Advanced |
|  | Hover | `island.main.input.hover` | Advanced |
|  | Scroll up | `island.main.input.scroll_up` | Advanced |
|  | Scroll down | `island.main.input.scroll_down` | Advanced |
|  | Shift + scroll up | `island.main.input.shift_scroll_up` | Advanced |
|  | Shift + scroll down | `island.main.input.shift_scroll_down` | Advanced |

### Quick settings (`quick`)

| card | row | key | |
|---|---|---|---|
| **Tiles** | Tiles | `quick.tiles` |  |
|  | Wi-Fi shows the network | `quick.value.wifi` |  |
|  | Sound shows the level | `quick.value.volume` |  |
|  | Power shows the charge | `quick.value.power` |  |
|  | Card look | `quick.style` | Advanced |
|  | Quick settings button opens the sidebar | `sidebar.from_bar` |  |
| **Clicks on the tiles** | A click on Wi-Fi | `quick.click.wifi` | Advanced |
|  | A click on Bluetooth | `quick.click.bluetooth` | Advanced |
|  | A click on Focus | `quick.click.focus` | Advanced |
|  | A click on sound | `quick.click.volume` | Advanced |
|  | A click on the microphone | `quick.click.mic` | Advanced |
|  | A click on power | `quick.click.power` | Advanced |
|  | A click on keep awake | `quick.click.caffeine` | Advanced |
|  | A click on night light | `quick.click.nightlight` | Advanced |
|  | A click on dark mode | `quick.click.darkmode` | Advanced |
|  | A click on airplane mode | `quick.click.airplane` | Advanced |
|  | A click on the recorder | `quick.click.recorder` | Advanced |
| **Screen recorder** | Folder | `recorder.directory` |  |
|  | Record sound | `recorder.audio` |  |
|  | Recorder | `recorder.backend` | Advanced |

### Sidebars (`sidebar`)

| card | row | key | |
|---|---|---|---|
| **Right sidebar** | Sections | `sidebar.right.sections` |  |
|  | Layout | `sidebar.right.mode` |  |
|  | Width | `sidebar.right.width` | Advanced |
|  | Visibility | `sidebar.right.visibility` |  |
|  | Pinned | `sidebar.right.pinned` | Advanced |
|  | Keep space | `sidebar.right.reserve` | Advanced |
|  | Draw mode | `sidebar.right.draw` | Advanced |
| **Left sidebar** | Sections | `sidebar.left.sections` |  |
|  | Layout | `sidebar.left.mode` |  |
|  | Width | `sidebar.left.width` | Advanced |
|  | Visibility | `sidebar.left.visibility` |  |
|  | Pinned | `sidebar.left.pinned` | Advanced |
|  | Keep space | `sidebar.left.reserve` | Advanced |
|  | Draw mode | `sidebar.left.draw` | Advanced |
| **Top sidebar** | Sections | `sidebar.top.sections` |  |
|  | Layout | `sidebar.top.mode` |  |
|  | Width | `sidebar.top.span` |  |
|  | Visibility | `sidebar.top.visibility` |  |
|  | Pinned | `sidebar.top.pinned` | Advanced |
|  | Keep space | `sidebar.top.reserve` | Advanced |
|  | Draw mode | `sidebar.top.draw` | Advanced |
|  | Share of the edge | `sidebar.top.length` | Advanced |
|  | Height | `sidebar.top.height` | Advanced |
| **Bottom sidebar** | Sections | `sidebar.bottom.sections` |  |
|  | Layout | `sidebar.bottom.mode` |  |
|  | Width | `sidebar.bottom.span` |  |
|  | Visibility | `sidebar.bottom.visibility` |  |
|  | Pinned | `sidebar.bottom.pinned` | Advanced |
|  | Keep space | `sidebar.bottom.reserve` | Advanced |
|  | Draw mode | `sidebar.bottom.draw` | Advanced |
|  | Share of the edge | `sidebar.bottom.length` | Advanced |
|  | Height | `sidebar.bottom.height` | Advanced |
| **All sidebars** | Keep a closed sidebar ready | `sidebar.keep_loaded` | Advanced |

### Dock (`dock`)

| card | row | key | |
|---|---|---|---|
| **Dock** | App dock | `dock.enabled` |  |
|  | Edge | `dock.edge` |  |
|  | Visibility | `dock.visibility` |  |
|  | Pinned apps | `dock.pinned` |  |
|  | Running apps | `dock.show_running` |  |
|  | Icon size | `dock.icon_size` |  |
|  | Keep space | `dock.reserve` | Advanced |
|  | Draw mode | `dock.draw` | Advanced |

### Desktop (`desktop`)

| card | row | key | |
|---|---|---|---|
| **Widgets** | Desktop widgets | `desktop.enabled` |  |
|  | Clock | `desktop.clock` |  |
|  | Calendar | `desktop.calendar` |  |
|  | Now playing | `desktop.media` |  |
|  | Cards on the right | `desktop.right` |  |
|  | Cards on the left | `desktop.left` |  |
|  | Posted | `desktop.post` |  |
|  | Side for other cards | `desktop.side` | Advanced |
|  | Moving level bars | `desktop.media_bars` | Advanced |
|  | Hidden cards | `desktop.hidden` | Advanced |

### Launcher (`launcher`)

| card | row | key | |
|---|---|---|---|
| **Launcher** | Opens | `launcher.place` |  |
|  | Across | `launcher.place_x` |  |
|  | Down | `launcher.place_y` |  |
|  | Web search | `launcher.web_search` |  |
|  | Terminal command | `launcher.terminal` |  |
|  | Appearance menu opens | `launcher.appearance_opens` | Advanced |
|  | Appearance menu preview | `launcher.appearance_preview` | Advanced |
|  | Separate app scopes | `launcher.systemd_scope` | Advanced |
| **The bar's button** | Launcher button logo | `launcher.button_logo` |  |
|  | Your image | `launcher.button_icon` |  |
|  | Logo colour | `launcher.logo_tint` |  |

### Notifications and sounds (`notifications`)

| card | row | key | |
|---|---|---|---|
| **Notifications** | Do not disturb | `notifications.dnd` |  |
|  | Notification server | `notifications.server` |  |
|  | History size | `notifications.history_max` | Advanced |
| **On-screen display** | Where it shows | `osd.place` |  |
|  | Edge | `osd.edge` | Advanced |
|  | How long it stays | `osd.timeout_ms` | Advanced |
|  | Volume | `osd.volume` |  |
|  | Microphone mute | `osd.mic` |  |
|  | Brightness | `osd.brightness` |  |
|  | Keyboard layout | `osd.layout` |  |
| **Sounds** | Sounds | `theme.sounds` |  |

## System

### Windows and apps (`windows`)

| card | row | key | |
|---|---|---|---|
| **Windows** | Window corners | `theme.shape.radius_windows` |  |
|  | Window frames | `theme.window_frame` |  |
|  | Window frame colour | `theme.window_frame_color` |  |
|  | See-through unfocused windows | `theme.inactive_transparent` |  |
|  | Unfocused opacity | `theme.inactive_opacity` |  |
|  | Window title bars | `theme.window_titlebars` |  |
| **Apps that follow** | Apps that follow | `theme.export` |  |
|  | Fonts in apps | `theme.export_fonts` |  |
|  | Websites too | `theme.export_fonts_pages` |  |
|  | Icons for apps | `theme.icon_theme` |  |
|  | Terminals keep their own palette | `theme.colors.real_palettes` |  |
|  | Translucent browser | `theme.browser_translucent` |  |
|  | Material in browsers | `theme.browser_material` | Advanced |
|  | Material strength in browsers | `theme.browser_material_strength` | Advanced |
|  | Translucent pages | `theme.browser_translucent_pages` | Advanced |
| **Pointer** | The style's pointer | `cursor.theme` |  |
|  | Pointer size | `cursor.size` |  |
| **Workspaces in the bar** | Show empty workspaces | `modules.workspaces.empty` |  |
|  | Marks | `modules.workspaces.marks` |  |
|  | Switching animation | `modules.workspaces.motion` |  |
|  | Scroll to switch | `modules.workspaces.scroll` |  |
|  | Hover previews | `modules.workspaces.previews` |  |
| **Window list in the bar** | Most windows shown | `modules.windows.max` |  |
|  | Middle click closes | `modules.windows.middle_close` |  |
|  | Hover previews | `modules.windows.previews` |  |
| **Settings app** | Settings opens as | `settings.window` |  |

### Power and screen (`power`)

| card | row | key | |
|---|---|---|---|
| **When idle** | Idle actions | `idle.enabled` |  |
|  | Dim after | `idle.dim_after` |  |
|  | Lock after | `idle.lock_after` |  |
|  | Screens off after | `idle.screen_off_after` |  |
|  | Suspend after | `idle.suspend_after` |  |
|  | Stay awake while media plays | `idle.inhibit_while_media` |  |
| **Night light** | Night light | `night_light.enabled` |  |
|  | Warmth | `night_light.temperature` |  |
|  | Schedule | `night_light.schedule` |  |
|  | From | `night_light.start` |  |
|  | Until | `night_light.end` |  |
| **Location** | Set the place by hand | `location.manual` |  |
|  | Latitude | `location.latitude` |  |
|  | Longitude | `location.longitude` |  |
|  | Name of the place | `location.name` |  |
| **Lightweight mode** | Lightweight mode | `lightweight.on` |  |
|  | Automatically | `lightweight.auto` |  |
|  | Low battery at | `lightweight.low_at` |  |

### Accessibility (`accessibility`)

| card | row | key | |
|---|---|---|---|
| **Modes** | Reduce motion | `a11y.reduce_motion` |  |
|  | Reduce transparency | `a11y.reduce_transparency` |  |
|  | High contrast | `a11y.high_contrast` |  |
|  | Large text | `a11y.large_text` |  |
|  | Colour-blind adjustment | `theme.colors.colorblind` |  |

### Keys (`keys`)

| card | row | key | |
|---|---|---|---|
| **Shortcuts** | Shortcuts for the compositor | `keys.write` |  |
|  | Launcher | `keys.launcher` |  |
|  | Notification centre | `keys.notifications` |  |
|  | Right sidebar | `keys.sidebar_right` |  |
|  | Left sidebar | `keys.sidebar_left` |  |
|  | Top sidebar | `keys.sidebar_top` |  |
|  | Bottom sidebar | `keys.sidebar_bottom` |  |
|  | Quick settings | `keys.quick` |  |
|  | Session menu | `keys.session_menu` |  |
|  | Lock the screen | `keys.lock` |  |
|  | Settings | `keys.settings` |  |
|  | Web dock | `keys.webdock` |  |
|  | Top bar | `keys.bar_top` | Advanced |
|  | Bottom bar | `keys.bar_bottom` | Advanced |
|  | Left bar | `keys.bar_left` | Advanced |
|  | Right bar | `keys.bar_right` | Advanced |
|  | Dock | `keys.dock` | Advanced |
|  | Volume up | `keys.volume_up` | Advanced |
|  | Volume down | `keys.volume_down` | Advanced |
|  | Mute | `keys.mute` | Advanced |
|  | Brightness up | `keys.brightness_up` | Advanced |
|  | Brightness down | `keys.brightness_down` | Advanced |

## Mods

### AI (`mods.ai`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Provider | `mods.ai.provider` |  |
|  | Ollama address | `mods.ai.ollama_url` |  |
|  | Ollama model | `mods.ai.ollama_model` |  |
|  | OpenAI-compatible address | `mods.ai.openai_url` |  |
|  | OpenAI-compatible model | `mods.ai.openai_model` |  |
|  | OpenAI-compatible key: environment variable | `mods.ai.openai_key_env` |  |
|  | Anthropic model | `mods.ai.anthropic_model` |  |
|  | Anthropic key: environment variable | `mods.ai.anthropic_key_env` |  |
|  | Instructions | `mods.ai.system_prompt` |  |
|  | OpenAI-compatible key: secret-tool attributes | `mods.ai.openai_key_secret` | Advanced |
|  | Anthropic address | `mods.ai.anthropic_url` | Advanced |
|  | Anthropic key: secret-tool attributes | `mods.ai.anthropic_key_secret` | Advanced |
|  | Longest answer | `mods.ai.max_tokens` | Advanced |
|  | Conversations kept | `mods.ai.history` | Advanced |

### Anki (`mods.anki`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Deck to review | `mods.anki.deck` |  |
|  | Starting Anki | `mods.anki.start` |  |
|  | Play sounds | `mods.anki.autoplay` |  |
|  | Close Anki after | `mods.anki.close_after` |  |
|  | Sync after a review | `mods.anki.sync_after` |  |
|  | Streak in the bar | `mods.anki.glance_streak` |  |
|  | Remind me on the Island | `mods.anki.island_due` |  |
|  | Reviews in the clock's month | `mods.anki.daymarks` |  |
|  | Anki's window | `mods.anki.window` |  |
|  | Large card | `mods.anki.large` |  |
|  | Opens | `mods.anki.panel_place` |  |
|  | Launcher prefix | `mods.anki.launcher_prefix` | Advanced |
|  | Read Anki every | `mods.anki.refresh` | Advanced |
|  | AnkiConnect's address | `mods.anki.url` | Advanced |
|  | The day starts at | `mods.anki.rollover` | Advanced |
|  | Learn ahead | `mods.anki.learn_ahead` | Advanced |
|  | Deck for new notes | `mods.anki.add_deck` | Advanced |
|  | Note type for new notes | `mods.anki.add_model` | Advanced |
|  | Tags for new notes | `mods.anki.add_tags` | Advanced |

### Automations (`mods.automations`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Rules | `mods.automations.rules` |  |
|  | Pause all | `mods.automations.paused` |  |
|  | Opens | `mods.automations.panel_place` |  |
|  | Runs a minute before a rule is held | `mods.automations.storm` | Advanced |
|  | Wait for an answer | `mods.automations.ask_timeout` | Advanced |
|  | Runs kept in the log | `mods.automations.log_size` | Advanced |

### Calendar (`mods.calendar`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Calendars | `mods.calendar.sources` |  |
|  | Also read khal | `mods.calendar.khal` |  |
|  | Upcoming event in the island | `mods.calendar.peek` |  |
|  | Show events on the frame | `mods.calendar.ambient` |  |
|  | Do not disturb during events | `mods.calendar.quiet` |  |
|  | Refresh feeds every | `mods.calendar.refresh` | Advanced |
|  | Show it this early | `mods.calendar.peek_minutes` | Advanced |
|  | Start filling this early | `mods.calendar.ambient_minutes` | Advanced |

### Easter eggs (`mods.easter-eggs`)

| card | row | key | |
|---|---|---|---|
| **Settings** | How often | `mods.easter-eggs.frequency` |  |

### Handwriting (`mods.handwriting`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Letters to draw | `mods.handwriting.letters` |  |
|  | Pen for a new font | `mods.handwriting.default_pen` |  |
|  | Letter spacing | `mods.handwriting.spacing` |  |
|  | Writing lines | `mods.handwriting.guides` |  |
|  | Letter shadow | `mods.handwriting.shadow` |  |
|  | Go on after saving | `mods.handwriting.next_letter` |  |
|  | Opens | `mods.handwriting.panel_place` |  |

### Health (`mods.health`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Source | `mods.health.source` |  |
|  | In the bar, in this order | `mods.health.glance` |  |
|  | On the cards, in this order | `mods.health.card` |  |
|  | Live heart rate during desk hours | `mods.health.live_auto` |  |
|  | Desk hours | `mods.health.live_hours` |  |
|  | Break reminders | `mods.health.breaks` |  |
|  | Stress that counts as high | `mods.health.break_stress` | Advanced |
|  | For how long | `mods.health.break_minutes` | Advanced |
|  | Heart rate above resting | `mods.health.break_hr_margin` | Advanced |
|  | At most once every | `mods.health.break_cooldown` | Advanced |
|  | Morning brief | `mods.health.brief` |  |
|  | Walk suggestions | `mods.health.walk` |  |
|  | Fewer steps than | `mods.health.walk_steps` | Advanced |
|  | Wind-down | `mods.health.winddown` |  |
|  | Bedtime | `mods.health.bedtime` |  |
|  | Sleep on the calendar | `mods.health.daymarks` |  |
|  | Hide while sharing the screen | `mods.health.hide_when_sharing` |  |
|  | Maximum heart rate | `mods.health.max_hr` | Advanced |
|  | Fetch every | `mods.health.refresh` | Advanced |
|  | Keep history for | `mods.health.keep_days` | Advanced |
|  | Fetch history back | `mods.health.backfill_days` | Advanced |

### Lyrics (`mods.lyrics`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Look lyrics up online | `mods.lyrics.online` |  |
|  | Current line in the bar | `mods.lyrics.bar_line` |  |
|  | Timing offset | `mods.lyrics.offset_ms` | Advanced |

### Pointer effects (`mods.pointer`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Decoration | `mods.pointer.decoration` |  |

### Screen time (`mods.screentime`)

| card | row | key | |
|---|---|---|---|
| **Settings** | The bar shows | `mods.screentime.glance` |  |
|  | Daily limit | `mods.screentime.daily_limit` |  |
|  | App limits | `mods.screentime.limits` |  |
|  | Private apps | `mods.screentime.private` |  |
|  | Hide app names while sharing the screen | `mods.screentime.hide_when_sharing` |  |
|  | Marks in the clock's month | `mods.screentime.daymarks` |  |
|  | Keep the record for | `mods.screentime.keep_days` | Advanced |

### Sessions (`mods.sessions`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Projects | `mods.sessions.projects` |  |
|  | Open in | `mods.sessions.open_in` |  |
|  | List | `mods.sessions.list` |  |
|  | noren | `mods.sessions.command` | Advanced |
|  | Terminal window | `mods.sessions.window_command` | Advanced |
|  | Launcher prefix | `mods.sessions.launcher_prefix` | Advanced |

### System monitor (`mods.sysmon`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Show in the bar, in this order | `mods.sysmon.show` |  |
|  | In the bar | `mods.sysmon.glance` |  |
|  | Watch for sustained trouble | `mods.sysmon.watch` |  |
|  | Notify once in trouble | `mods.sysmon.notify` |  |
|  | Mark the frame's edge in trouble | `mods.sysmon.ambient` |  |
|  | Paused | `mods.sysmon.paused` |  |
|  | Sampling interval | `mods.sysmon.interval` | Advanced |
|  | Temperature sensor | `mods.sysmon.temp_sensor` | Advanced |
|  | Terminal for Open in btop | `mods.sysmon.terminal` | Advanced |
|  | Critical for | `mods.sysmon.sustain` | Advanced |
|  | CPU: activity from | `mods.sysmon.cpu_activity` | Advanced |
|  | CPU: critical from | `mods.sysmon.cpu_critical` | Advanced |
|  | Memory: activity from | `mods.sysmon.mem_activity` | Advanced |
|  | Memory: critical from | `mods.sysmon.mem_critical` | Advanced |
|  | Temperature: activity from | `mods.sysmon.temp_activity` | Advanced |
|  | Temperature: critical from | `mods.sysmon.temp_critical` | Advanced |

### Tasks (`mods.tasks`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Tasks file | `mods.tasks.file` |  |
|  | Note file | `mods.tasks.notes_file` |  |
|  | Keep today's done tasks | `mods.tasks.show_done` |  |
|  | Open count in the bar | `mods.tasks.bar_count` |  |

### Terminal (`mods.terminal`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Shell | `mods.terminal.shell` |  |
|  | Start in | `mods.terminal.start_dir` |  |
|  | Favourite folders | `mods.terminal.favourites` |  |
|  | Drops from | `mods.terminal.place` |  |
|  | Edge | `mods.terminal.edge` |  |
|  | Width | `mods.terminal.width` |  |
|  | Height | `mods.terminal.height` |  |
|  | Keep open | `mods.terminal.pinned` |  |
|  | Hide when I click elsewhere | `mods.terminal.hide_on_blur` |  |
|  | Font | `mods.terminal.font` |  |
|  | Font size | `mods.terminal.font_size` |  |
|  | Background | `mods.terminal.opacity` |  |
|  | Bar module | `mods.terminal.bar_mode` |  |
|  | Commands run in | `mods.terminal.run_in` |  |
|  | Folders open in | `mods.terminal.dir_opens` |  |
|  | Length along the edge | `mods.terminal.length` | Advanced |
|  | Position | `mods.terminal.anchor` | Advanced |
|  | Offset across | `mods.terminal.offset_x` | Advanced |
|  | Offset down | `mods.terminal.offset_y` | Advanced |
|  | Heights per screen | `mods.terminal.sizes` | Advanced |
|  | Scrollback | `mods.terminal.scrollback` | Advanced |
|  | After a command from the bar | `mods.terminal.input_target` | Advanced |
|  | Launcher prefix | `mods.terminal.run_prefix` | Advanced |

### Timer (`mods.timer`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Presets | `mods.timer.presets` |  |
|  | Focus | `mods.timer.focus_minutes` |  |
|  | Short break | `mods.timer.short_break_minutes` |  |
|  | Long break | `mods.timer.long_break_minutes` |  |
|  | Rounds | `mods.timer.rounds` |  |
|  | Move on by itself | `mods.timer.auto_advance` |  |
|  | Quiet while focusing | `mods.timer.focus_quiet` |  |
|  | Daily goal | `mods.timer.daily_goal` |  |
|  | Show on the frame | `mods.timer.ambient` |  |
|  | Sound | `mods.timer.sound` |  |
|  | Workday | `mods.timer.workday` | Advanced |

### Voice (`mods.voice`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Language | `mods.voice.language` |  |
|  | Recognition | `mods.voice.recognizer` |  |
|  | Model | `mods.voice.model` |  |
|  | Dictation goes in by | `mods.voice.deliver` |  |
|  | Clean up | `mods.voice.cleanup` |  |
|  | Style | `mods.voice.style` |  |
|  | Words to spell right | `mods.voice.vocabulary` |  |
|  | Snippets | `mods.voice.snippets` |  |
|  | The AI helps with commands | `mods.voice.commands_ai` |  |
|  | Ask before every command | `mods.voice.confirm_all` |  |
|  | Read the AI's answers aloud | `mods.voice.speak_replies` |  |
|  | Speaking voice | `mods.voice.voice` |  |
|  | Transcribe recordings | `mods.voice.auto_transcribe` |  |
|  | Keep recordings for | `mods.voice.keep_days` |  |
|  | Sounds | `mods.voice.cues` |  |
|  | Stop after a pause | `mods.voice.auto_stop` | Advanced |
|  | Model file | `mods.voice.model_file` | Advanced |
|  | Per-app style | `mods.voice.apps` | Advanced |
|  | Longest turn | `mods.voice.max_seconds` | Advanced |
|  | Turns remembered | `mods.voice.history` | Advanced |
|  | Wait for the AI | `mods.voice.ai_timeout` | Advanced |
|  | Cloud address | `mods.voice.cloud_url` | Advanced |
|  | Cloud model | `mods.voice.cloud_model` | Advanced |
|  | Key: environment variable | `mods.voice.cloud_key_env` | Advanced |
|  | Key: secret-tool attributes | `mods.voice.cloud_key_secret` | Advanced |
|  | Launcher prefix | `mods.voice.launcher_prefix` | Advanced |
|  | Opens | `mods.voice.panel_place` | Advanced |

### Wallpaper (`mods.wallpaper`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Folders | `mods.wallpaper.folders` |  |
|  | Fit | `mods.wallpaper.fit` |  |
|  | Transition | `mods.wallpaper.transition` |  |
|  | Rotate every | `mods.wallpaper.rotate` |  |
|  | Rotation order | `mods.wallpaper.rotate_order` |  |
|  | Restore on start | `mods.wallpaper.restore` |  |
|  | Wallhaven | `mods.wallpaper.wallhaven` |  |
|  | Wallhaven API key | `mods.wallpaper.wallhaven_api_key` |  |
|  | Backend | `mods.wallpaper.backend` | Advanced |
|  | Crop anchor | `mods.wallpaper.crop_anchor` | Advanced |
|  | Transition length | `mods.wallpaper.transition_duration` | Advanced |
|  | Wipe angle | `mods.wallpaper.transition_angle` | Advanced |
|  | Each output on its own timer | `mods.wallpaper.rotate_per_output` | Advanced |

### Weather (`mods.weather`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Place | `mods.weather.place` |  |
|  | Units | `mods.weather.units` |  |
|  | Rain-soon alerts | `mods.weather.rain_alerts` |  |
|  | Show rain and storms on the frame | `mods.weather.ambient` |  |
|  | Forecast in the clock's month | `mods.weather.daymarks` |  |
|  | Refresh every (minutes) | `mods.weather.refresh` | Advanced |
|  | Bar text | `mods.weather.bar_template` | Advanced |

### Web dock (`mods.webdock`)

| card | row | key | |
|---|---|---|---|
| **Settings** | Pins | `mods.webdock.pins` |  |
|  | Default view | `mods.webdock.default_view` |  |
|  | Page style | `mods.webdock.page_style` |  |
|  | Search engine | `mods.webdock.search` |  |
|  | Strip | `mods.webdock.content` |  |
|  | Links that open a new tab | `mods.webdock.new_tabs` |  |
|  | Edge | `mods.webdock.edge` |  |
|  | Reveal on hover | `mods.webdock.hover` |  |
|  | Card size in the bar | `mods.webdock.card_size` |  |
|  | Keep the dock open | `mods.webdock.pinned` |  |
|  | Reserve space while kept open | `mods.webdock.reserve` |  |
|  | Reopen the last page | `mods.webdock.reopen_last` |  |
|  | Show the open site in the bar | `mods.webdock.bar_site` |  |
|  | Show what plays in the bar | `mods.webdock.bar_playing` |  |
|  | Phone width (px) | `mods.webdock.width` | Advanced |
|  | Large size (%) | `mods.webdock.large` | Advanced |
|  | Card size per screen | `mods.webdock.sizes` | Advanced |
|  | Launcher prefix | `mods.webdock.launcher_prefix` | Advanced |
|  | Unload after unused (minutes) | `mods.webdock.unload_after` | Advanced |
|  | Sites kept loaded | `mods.webdock.max_loaded` | Advanced |
|  | Hovering the edge brings the page there | `mods.webdock.hover_takes_page` | Advanced |
|  | Show the sites' own icons | `mods.webdock.site_icons` | Advanced |
|  | Sites on the bar at most | `mods.webdock.bar_sites_max` | Advanced |
|  | Edge indicator | `mods.webdock.indicator` | Advanced |
|  | Strip width (px) | `mods.webdock.strip` | Advanced |
