import QtQuick
import "../core"

// GlanceText (qs.kit, W118): the words and figures of a bar glance — small and bold with even digits, the way the
// shell's own modules show theirs (Volume, Battery, the layout), so a bar of core modules and mods reads as one line.
// Set `color` for a state, `elide` and `width` for a name. A TextMetrics takes its `font`.
Label {
    font.pixelSize: Theme.fsCaption
    font.weight: Theme.wBold
    font.features: ({ "tnum": 1 })
}
