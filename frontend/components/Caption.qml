import QtQuick
import "../core"

// Caption (qs.kit, W118): the small capital line that names a card or a part of one (the desk's cards, a panel's
// sections): the secondary ink, bold, spaced. A screen reader hears a heading.
Label {
    dim: true
    elide: Text.ElideRight
    font.pixelSize: Theme.fsCaption
    font.weight: Theme.wBold
    font.letterSpacing: 1
    font.capitalization: Font.AllUppercase
    Accessible.role: Accessible.Heading
    Accessible.name: text
    TextFx { title: true }
}
