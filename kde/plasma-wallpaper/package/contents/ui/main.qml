/*
 * Framefork KDE Plasma 6 wallpaper bootstrap.
 *
 * Plasma creates a wallpaper item for each desktop containment. Screen is
 * intentionally read from this item so each instance reports its own output.
 * The current surface is a diagnostic preview; the Rust renderer/daemon is
 * connected in a later milestone.
 */

import QtQuick
import org.kde.plasma.plasmoid

WallpaperItem {
    id: root

    readonly property string outputName: Screen.name || "Unknown output"
    readonly property int outputWidth: Screen.width
    readonly property int outputHeight: Screen.height
    readonly property int outputX: Screen.virtualX
    readonly property int outputY: Screen.virtualY
    readonly property real outputScale: Screen.devicePixelRatio

    Rectangle {
        anchors.fill: parent

        gradient: Gradient {
            GradientStop { position: 0.0; color: "#101827" }
            GradientStop { position: 0.55; color: "#172d43" }
            GradientStop { position: 1.0; color: "#251d3d" }
        }

        Rectangle {
            width: Math.min(parent.width, parent.height) * 0.62
            height: width
            radius: width / 2
            x: parent.width * 0.58 - width / 2
            y: parent.height * 0.48 - height / 2
            opacity: 0.22
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#58c4dd" }
                GradientStop { position: 1.0; color: "#7967d8" }
            }
        }

        Column {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.margins: Math.max(28, Math.min(parent.width, parent.height) * 0.045)
            spacing: 10

            Text {
                text: "FRAMEFORK"
                color: "#f4f7fb"
                font.pixelSize: Math.max(22, Math.min(root.width, root.height) * 0.038)
                font.weight: Font.DemiBold
                font.letterSpacing: 4
            }

            Text {
                text: "KDE PLASMA 6 · WALLPAPER PREVIEW"
                color: "#9bc5d5"
                font.pixelSize: 12
                font.letterSpacing: 1.6
            }

            Rectangle {
                width: 54
                height: 2
                color: "#58c4dd"
            }

            Text {
                text: root.outputName
                    + "  ·  " + root.outputWidth + " × " + root.outputHeight
                    + "  ·  " + Math.round(root.outputScale * 100) + "%"
                    + "  ·  (" + root.outputX + ", " + root.outputY + ")"
                color: "#d4deea"
                font.pixelSize: 13
            }

            Text {
                text: "Diagnostic surface — Rust renderer not connected yet"
                color: "#93a4b7"
                font.pixelSize: 11
            }
        }

        Text {
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 24
            text: "PLASMA 6"
            color: "#a9c5d5"
            opacity: 0.8
            font.pixelSize: 11
            font.letterSpacing: 2
        }
    }

    Component.onCompleted: {
        root.loading = false;
        console.info(
            "[Framefork] KDE wallpaper instance ready:",
            root.outputName,
            root.outputWidth + "x" + root.outputHeight,
            "scale=" + root.outputScale,
            "origin=(" + root.outputX + "," + root.outputY + ")"
        );
    }
}
