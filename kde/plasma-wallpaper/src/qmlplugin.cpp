#include "daemonclient.h"
#include "frameimageitem.h"

#include <QQmlExtensionPlugin>
#include <qqml.h>

class FrameforkKdeBridgePlugin final : public QQmlExtensionPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QQmlExtensionInterface_iid)

public:
    void registerTypes(const char *uri) override
    {
        qmlRegisterType<Framefork::DaemonClient>(uri, 1, 0, "DaemonClient");
        qmlRegisterType<Framefork::FrameImageItem>(uri, 1, 0, "FrameImageItem");
    }
};

#include "qmlplugin.moc"
