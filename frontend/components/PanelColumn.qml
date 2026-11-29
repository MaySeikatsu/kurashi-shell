import QtQuick
import "../core"

// PanelColumn (rule 10, session 38): a mod panel's body — its rows a pad apart, and the look's loading line in their
// place until the mod's document is served (`ready`). The caller sets the width; the rows are its children, after the
// loading line.
Column {
    id: pc
    property bool ready: false
    property string loadingWords: ""
    spacing: Theme.pad
    LoadingText {
        visible: !pc.ready
        loading: visible
        words: pc.loadingWords
    }
}
