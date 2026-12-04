import QtQuick
import QtQuick.Shapes
import qs.core

// A history of the last samples, oldest left, newest at the right edge (docs/ux/sysmon.md "History"). `capacity` is the
// number of samples the full width holds (60 in the panel, 30 in the bar), so a short history sits at the right edge
// rather than stretching. `ceiling` fixes the scale (100 for percentages); 0 fits the data. `area` fills under the line in
// the stroke's colour, faintly (the panel's chart); `marks` draws the levels in effect as hairlines across it (the activity
// level dashed in the warning colour, the critical one in the error colour), so a line that crosses one reads at once.
// Screen readers get the owner's description, never the pixels. Repaints when its values change (the summary's interval).
Shape {
    id: spark
    property var values: []
    property real ceiling: 100
    property int capacity: 60
    property color stroke: Theme.dim
    property bool area: false
    // [activity, critical] in the values' unit; null or 0 for a level that is off.
    property var marks: []
    property string description: ""

    implicitWidth: 120
    implicitHeight: 28
    preferredRendererType: Shape.CurveRenderer
    Accessible.role: Accessible.Graphic
    Accessible.name: description

    readonly property var pts: points()
    readonly property real ceil: spark.ceiling > 0 ? spark.ceiling : Math.max(1, Math.max.apply(null, (spark.values || []).concat([1])))

    function yOf(v) {
        var h = spark.height - 2
        return 1 + h - Math.min(1, Math.max(0, v / spark.ceil)) * h
    }

    // Points of the line, one per sample; a single sample draws nothing (there is no line yet).
    function points() {
        var v = spark.values || []
        var n = v.length
        if (n < 2) return []
        var w = spark.width
        var step = w / Math.max(1, spark.capacity - 1)
        var out = []
        for (var i = 0; i < n; i++) out.push(Qt.point(w - (n - 1 - i) * step, yOf(v[i])))
        return out
    }

    function areaOf() {
        var p = spark.pts
        if (p.length < 2) return []
        var out = [Qt.point(p[0].x, spark.height)]
        for (var i = 0; i < p.length; i++) out.push(p[i])
        out.push(Qt.point(p[p.length - 1].x, spark.height))
        return out
    }

    function markY(i) {
        var m = spark.marks && spark.marks.length > i ? spark.marks[i] : null
        return m !== null && m !== undefined && m > 0 && m < spark.ceil ? yOf(m) : -1
    }

    // The faint fill under the line.
    ShapePath {
        strokeColor: "transparent"
        strokeWidth: 0
        fillColor: spark.area ? Qt.alpha(spark.stroke, 0.16) : "transparent"
        PathPolyline { path: spark.area ? spark.areaOf() : [] }
    }
    // The baseline: a faint rule along the bottom, so a short history still reads as a chart area.
    ShapePath {
        strokeColor: Qt.alpha(Theme.outline, 0.6)
        strokeWidth: 1
        fillColor: "transparent"
        PathPolyline { path: [Qt.point(0, spark.height - 0.5), Qt.point(spark.width, spark.height - 0.5)] }
    }
    // The levels in effect.
    ShapePath {
        strokeColor: spark.markY(0) >= 0 ? Qt.alpha(Theme.warning, 0.7) : "transparent"
        strokeWidth: 1
        strokeStyle: ShapePath.DashLine
        dashPattern: [3, 3]
        fillColor: "transparent"
        PathPolyline { path: spark.markY(0) >= 0 ? [Qt.point(0, spark.markY(0)), Qt.point(spark.width, spark.markY(0))] : [] }
    }
    ShapePath {
        strokeColor: spark.markY(1) >= 0 ? Qt.alpha(Theme.error, 0.7) : "transparent"
        strokeWidth: 1
        fillColor: "transparent"
        PathPolyline { path: spark.markY(1) >= 0 ? [Qt.point(0, spark.markY(1)), Qt.point(spark.width, spark.markY(1))] : [] }
    }
    ShapePath {
        strokeColor: spark.stroke
        strokeWidth: 1.5
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap
        joinStyle: ShapePath.RoundJoin
        PathPolyline { path: spark.pts }
    }
}
