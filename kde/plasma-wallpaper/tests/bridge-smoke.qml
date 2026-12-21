import QtQml
import "package/contents/ui/bridge" as FrameforkBridge

QtObject {
    property var daemonClient: FrameforkBridge.DaemonClient {}
    property var frameImage: FrameforkBridge.FrameImageItem {}
}
