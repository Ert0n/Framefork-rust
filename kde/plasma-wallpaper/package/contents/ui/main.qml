/*
 * Framefork KDE Plasma 6 wallpaper integration.
 *
 * Plasma owns this surface. The Qt bridge registers each output with the Rust
 * daemon and paints RGBA frames published by its off-screen Vulkan renderer.
 */

import QtQuick
import org.kde.plasma.plasmoid
import "bridge" as FrameforkBridge

WallpaperItem {
    id: root

    // Set this to an absolute Wallpaper Engine scene directory or .pkg file.
    // The daemon may instead be started with --scene to select a default scene.
    property string scenePath: ""

    readonly property string outputName: Screen.name || "Unknown output"
    readonly property string outputId: Screen.name || "unknown-output"
    readonly property int outputX: Screen.virtualX
    readonly property int outputY: Screen.virtualY
    readonly property real outputScale: Screen.devicePixelRatio > 0
                                        ? Screen.devicePixelRatio
                                        : 1.0
    // Qt screen geometry is device-independent; the daemon stores physical pixels.
    readonly property int outputWidth: Math.max(1, Math.round(Screen.width * outputScale))
    readonly property int outputHeight: Math.max(1, Math.round(Screen.height * outputScale))

    FrameforkBridge.DaemonClient {
        id: daemon

        onDaemonAvailableChanged: {
            if (daemon.daemonAvailable) {
                displayUpdateTimer.restart();
                if (root.scenePath.length > 0) {
                    sceneLoadTimer.restart();
                }
            }
        }

        onRequestCompleted: (command, success, data, error) => {
            if (success) {
                console.info("[Framefork] KDE daemon request completed:", command);
            } else {
                console.warn("[Framefork] KDE daemon request failed:", command, error);
            }
        }
    }

    function registerOutput() {
        if (!daemon.daemonAvailable) {
            return;
        }
        daemon.registerDisplay(
            root.outputId,
            root.outputName,
            root.outputX,
            root.outputY,
            root.outputWidth,
            root.outputHeight,
            root.outputScale
        );
    }

    function loadSelectedScene() {
        if (!daemon.daemonAvailable || root.scenePath.trim().length === 0) {
            return;
        }
        daemon.loadScene(
            root.outputId,
            root.outputName,
            root.outputX,
            root.outputY,
            root.outputWidth,
            root.outputHeight,
            root.outputScale,
            root.scenePath
        );
    }

    function stopSelectedScene() {
        if (daemon.daemonAvailable) {
            daemon.stopScene(root.outputId);
        }
    }

    Timer {
        id: reconnectTimer
        interval: 3000
        repeat: true
        running: true

        onTriggered: {
            if (!daemon.daemonAvailable && !daemon.busy) {
                daemon.hello();
            }
        }
    }

    // Re-registering the output renews its daemon-side lease.
    // The daemon removes outputs that have not refreshed within 60 seconds.
    Timer {
        id: displayLeaseTimer
        interval: 15000
        repeat: true
        running: true

        onTriggered: {
            if (daemon.daemonAvailable && !daemon.busy) {
                root.registerOutput();
            }
        }
    }

    Timer {
        id: displayUpdateTimer
        interval: 150
        repeat: false
        onTriggered: root.registerOutput()
    }

    Timer {
        id: sceneLoadTimer
        interval: 350
        repeat: false
        onTriggered: root.loadSelectedScene()
    }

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
                text: "KDE PLASMA 6 · WALLPAPER"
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
                text: !daemon.daemonAvailable
                      ? "Control daemon offline"
                      : renderedFrame.frameAvailable
                        ? "Live scene rendering · Vulkan"
                        : root.scenePath.length > 0
                          ? "Loading selected scene…"
                          : "Daemon connected · awaiting scene selection"
                color: renderedFrame.frameAvailable ? "#83d6bd" : "#e4bd83"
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

    FrameforkBridge.FrameImageItem {
        id: renderedFrame
        anchors.fill: parent
        z: 1
        framePath: daemon.framePathForDisplay(root.outputId)
        visible: frameAvailable
    }

    onScenePathChanged: {
        if (root.scenePath.trim().length === 0) {
            root.stopSelectedScene();
        } else if (daemon.daemonAvailable) {
            sceneLoadTimer.restart();
        }
    }

    onOutputNameChanged: displayUpdateTimer.restart()
    onOutputXChanged: displayUpdateTimer.restart()
    onOutputYChanged: displayUpdateTimer.restart()
    onOutputWidthChanged: displayUpdateTimer.restart()
    onOutputHeightChanged: displayUpdateTimer.restart()
    onOutputScaleChanged: displayUpdateTimer.restart()

    Component.onCompleted: {
        root.loading = false;
        daemon.hello();
        console.info(
            "[Framefork] KDE wallpaper instance ready:",
            root.outputName,
            root.outputWidth + "x" + root.outputHeight,
            "scale=" + root.outputScale,
            "origin=(" + root.outputX + "," + root.outputY + ")"
        );
    }
}
