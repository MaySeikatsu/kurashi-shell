pragma Singleton
import QtQuick
import Quickshell
import "../core"

// svc.clock in words. Whoever shows it watches the document.
Singleton {
    readonly property var d: Store.docs["svc.clock"] || ({})
    readonly property string time: d.hh !== undefined ? d.hh + ":" + d.mm : ""
    readonly property var day: d.date ? new Date(d.date + "T12:00:00") : null
    readonly property var loc: Qt.locale((Store.docs["i18n"] || ({})).locale || "en")
    readonly property string date: day ? day.toLocaleDateString(loc, I18n.tr("mobile.date")) : ""
    readonly property string shortDate: day ? day.toLocaleDateString(loc, I18n.tr("mobile.date.short")) : ""
}
