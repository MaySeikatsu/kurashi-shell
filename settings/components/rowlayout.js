.pragma library
// Settings' two columns (W117): how wide a row's label column is beside its control, and the width under which the control
// goes under the label. One place, as a row and what the page puts beside it must line up.

var NARROW = 520

function labelW(w) { return Math.min(320, Math.max(180, w * 0.4)) }
// Where a row's control starts, and so a document that stands with it.
function controlX(w, pad) { return w > 0 && w < NARROW ? 0 : labelW(w) + pad }
