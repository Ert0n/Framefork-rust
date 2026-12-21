import QtQuick
import "package/contents/ui/bridge" as FrameforkBridge

Item {
    property var daemonClient: FrameforkBridge.DaemonClient {}

    FrameforkBridge.FrameImageItem {
        objectName: "frameImage"
    }
}
