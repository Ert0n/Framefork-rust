#include "daemonclient.h"

#include <QCryptographicHash>
#include <QDir>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonParseError>
#include <QLocalSocket>
#include <QMetaObject>
#include <QScreen>

namespace {
constexpr int kProtocolVersion = 1;
constexpr int kMaximumMessageBytes = 64 * 1024;
constexpr int kRequestTimeoutMs = 5000;
constexpr int kMaximumQueuedRequests = 128;
}

namespace Framefork {

DaemonClient::DaemonClient(QObject *parent)
    : QObject(parent)
{
    const QString runtimeDirectory = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (!runtimeDirectory.isEmpty()) {
        m_socketPath = QDir(runtimeDirectory).filePath("framefork/daemon.sock");
    }

    m_timeout.setSingleShot(true);
    connect(&m_timeout, &QTimer::timeout, this, [this]() {
        finishCurrent(false, {}, QStringLiteral("IPC request timed out"), true);
    });
}

QString DaemonClient::socketPath() const
{
    return m_socketPath;
}

void DaemonClient::setSocketPath(const QString &path)
{
    const QString cleanedPath = path.trimmed();
    if (m_socketPath == cleanedPath) {
        return;
    }
    if (m_socket != nullptr || !m_pending.isEmpty()) {
        setLastError(QStringLiteral("Cannot change the socket path while requests are pending"));
        return;
    }
    m_socketPath = cleanedPath;
    emit socketPathChanged();
}

bool DaemonClient::daemonAvailable() const
{
    return m_daemonAvailable;
}

bool DaemonClient::busy() const
{
    return m_busy;
}

QString DaemonClient::lastError() const
{
    return m_lastError;
}

void DaemonClient::hello()
{
    enqueue(QStringLiteral("hello"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("hello")},
                        {QStringLiteral("client_name"), QStringLiteral("framefork-kde")}});
}

void DaemonClient::registerDisplay(const QString &displayId,
                                   const QString &name,
                                   int x,
                                   int y,
                                   int width,
                                   int height,
                                   double scaleFactor)
{
    const QScreen *primaryScreen = QGuiApplication::primaryScreen();
    const bool isPrimary = primaryScreen != nullptr && primaryScreen->name() == name;

    const QJsonObject display{
        {QStringLiteral("id"), displayId},
        {QStringLiteral("name"), name},
        {QStringLiteral("x"), x},
        {QStringLiteral("y"), y},
        {QStringLiteral("width"), width},
        {QStringLiteral("height"), height},
        {QStringLiteral("scale_factor"), scaleFactor},
        {QStringLiteral("is_primary"), isPrimary},
    };
    enqueue(QStringLiteral("register_display"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("register_display")},
                        {QStringLiteral("display"), display}});
}

void DaemonClient::unregisterDisplay(const QString &displayId)
{
    enqueue(QStringLiteral("unregister_display"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("unregister_display")},
                        {QStringLiteral("display_id"), displayId}});
}

void DaemonClient::setWallpaper(const QString &displayId, const QString &wallpaperId)
{
    const QJsonValue value = wallpaperId.isEmpty()
                                 ? QJsonValue(QJsonValue::Null)
                                 : QJsonValue(wallpaperId);
    enqueue(QStringLiteral("set_wallpaper"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("set_wallpaper")},
                        {QStringLiteral("display_id"), displayId},
                        {QStringLiteral("wallpaper_id"), value}});
}

void DaemonClient::setPaused(const QString &displayId, bool paused)
{
    enqueue(QStringLiteral("set_paused"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("set_paused")},
                        {QStringLiteral("display_id"), displayId},
                        {QStringLiteral("paused"), paused}});
}

void DaemonClient::setMasterVolume(double volume)
{
    enqueue(QStringLiteral("set_master_volume"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("set_master_volume")},
                        {QStringLiteral("volume"), volume}});
}

void DaemonClient::getStatus()
{
    enqueue(QStringLiteral("get_status"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("get_status")}});
}

void DaemonClient::loadScene(const QString &displayId,
                             const QString &name,
                             int x,
                             int y,
                             int width,
                             int height,
                             double scaleFactor,
                             const QString &scenePath)
{
    const QString cleanedPath = scenePath.trimmed();
    if (cleanedPath.isEmpty()) {
        const QString error = QStringLiteral("Scene path must not be empty");
        setLastError(error);
        emit requestCompleted(QStringLiteral("set_scene"), false, {}, error);
        return;
    }

    const QScreen *primaryScreen = QGuiApplication::primaryScreen();
    const bool isPrimary = primaryScreen != nullptr && primaryScreen->name() == name;
    const QJsonObject display{
        {QStringLiteral("id"), displayId},
        {QStringLiteral("name"), name},
        {QStringLiteral("x"), x},
        {QStringLiteral("y"), y},
        {QStringLiteral("width"), width},
        {QStringLiteral("height"), height},
        {QStringLiteral("scale_factor"), scaleFactor},
        {QStringLiteral("is_primary"), isPrimary},
    };

    enqueue(QStringLiteral("set_scene"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("set_scene")},
                        {QStringLiteral("display"), display},
                        {QStringLiteral("scene_path"), cleanedPath}});
}

void DaemonClient::stopScene(const QString &displayId)
{
    enqueue(QStringLiteral("stop_scene"),
            QJsonObject{{QStringLiteral("type"), QStringLiteral("stop_scene")},
                        {QStringLiteral("display_id"), displayId}});
}

QString DaemonClient::framePathForDisplay(const QString &displayId) const
{
    const QString runtimeDirectory = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (runtimeDirectory.isEmpty() || displayId.isEmpty()) {
        return {};
    }
    const QByteArray digest = QCryptographicHash::hash(
                                  displayId.toUtf8(), QCryptographicHash::Sha256)
                                  .toHex();
    return QDir(runtimeDirectory).filePath(
        QStringLiteral("framefork/frames/%1.ffrgba").arg(QString::fromLatin1(digest)));
}

void DaemonClient::enqueue(const QString &commandName, const QJsonObject &command)
{
    if (m_pending.size() >= kMaximumQueuedRequests) {
        const QString error = QStringLiteral("IPC request queue is full");
        setLastError(error);
        emit requestCompleted(commandName, false, {}, error);
        return;
    }

    m_pending.enqueue(PendingRequest{commandName, command});
    setBusy(true);
    processNext();
}

void DaemonClient::processNext()
{
    if (m_socket != nullptr || !m_activeCommand.isEmpty()) {
        return;
    }
    if (m_pending.isEmpty()) {
        setBusy(false);
        return;
    }

    const PendingRequest pending = m_pending.dequeue();
    m_activeCommand = pending.commandName;
    m_activeRequestId = m_nextRequestId++;
    if (m_nextRequestId == 0) {
        m_nextRequestId = 1;
    }
    m_responseBuffer.clear();

    if (m_socketPath.isEmpty()) {
        finishCurrent(false, {},
                      QStringLiteral("XDG_RUNTIME_DIR is not set and no socket path was configured"),
                      true);
        return;
    }

    auto *socket = new QLocalSocket(this);
    m_socket = socket;

    connect(socket, &QLocalSocket::connected, this, [this, socket, pending]() {
        if (m_socket != socket) {
            return;
        }

        QByteArray frame(R"({"protocol_version":)");
        frame.append(QByteArray::number(kProtocolVersion));
        frame.append(R"(,"request_id":)");
        frame.append(QByteArray::number(static_cast<qulonglong>(m_activeRequestId)));
        frame.append(R"(,"command":)");
        frame.append(QJsonDocument(pending.command).toJson(QJsonDocument::Compact));
        frame.append("}\n");
        if (frame.size() > kMaximumMessageBytes) {
            finishCurrent(false, {}, QStringLiteral("IPC request exceeds the message limit"), true);
            return;
        }
        if (socket->write(frame) != frame.size()) {
            finishCurrent(false, {}, socket->errorString(), true);
            return;
        }
        socket->flush();
    });

    connect(socket, &QLocalSocket::readyRead, this, [this, socket]() {
        if (m_socket != socket) {
            return;
        }

        m_responseBuffer.append(socket->readAll());
        if (m_responseBuffer.size() > kMaximumMessageBytes) {
            finishCurrent(false, {}, QStringLiteral("IPC response exceeds the message limit"), true);
            return;
        }

        const qsizetype newline = m_responseBuffer.indexOf('\n');
        if (newline < 0) {
            return;
        }

        const QByteArray frame = m_responseBuffer.left(newline);
        QJsonParseError parseError;
        const QJsonDocument document = QJsonDocument::fromJson(frame, &parseError);
        if (parseError.error != QJsonParseError::NoError || !document.isObject()) {
            finishCurrent(false, {},
                          QStringLiteral("Invalid daemon response: %1").arg(parseError.errorString()),
                          true);
            return;
        }

        const QJsonObject response = document.object();
        const int version = response.value(QStringLiteral("protocol_version")).toInt(-1);
        const quint64 requestId = static_cast<quint64>(
            response.value(QStringLiteral("request_id")).toDouble(-1));
        if (version != kProtocolVersion || requestId != m_activeRequestId) {
            finishCurrent(false, {},
                          QStringLiteral("Daemon response version or request ID does not match"),
                          true);
            return;
        }

        const bool success = response.value(QStringLiteral("ok")).toBool(false);
        const QJsonObject data = response.value(QStringLiteral("data")).toObject();
        const QString error = response.value(QStringLiteral("error")).toString();
        finishCurrent(success, data, error);
    });

    connect(socket, &QLocalSocket::disconnected, this, [this, socket]() {
        if (m_socket == socket) {
            finishCurrent(false, {},
                          QStringLiteral("Daemon disconnected before sending a complete response"),
                          true);
        }
    });

    connect(socket, &QLocalSocket::errorOccurred, this,
            [this, socket](QLocalSocket::LocalSocketError) {
                if (m_socket == socket) {
                    finishCurrent(false, {}, socket->errorString(), true);
                }
            });

    m_timeout.start(kRequestTimeoutMs);
    socket->connectToServer(m_socketPath, QIODevice::ReadWrite);
}

void DaemonClient::finishCurrent(bool success,
                                 const QJsonObject &data,
                                 const QString &error,
                                 bool transportFailure)
{
    if (m_activeCommand.isEmpty()) {
        return;
    }

    m_timeout.stop();
    const QString command = m_activeCommand;
    m_activeCommand.clear();

    QLocalSocket *socket = m_socket;
    m_socket = nullptr;
    if (socket != nullptr) {
        disconnect(socket, nullptr, this, nullptr);
        socket->abort();
        socket->deleteLater();
    }

    if (transportFailure) {
        setDaemonAvailable(false);
    }
    if (command == QStringLiteral("hello")) {
        const bool validHello = success
                                && data.value(QStringLiteral("type")).toString() == QStringLiteral("hello")
                                && data.value(QStringLiteral("protocol_version")).toInt(-1) == kProtocolVersion;
        setDaemonAvailable(validHello);
        if (success && !validHello) {
            const QString helloError = QStringLiteral("Daemon returned an invalid hello response");
            setLastError(helloError);
            emit requestCompleted(command, false, data.toVariantMap(), helloError);
        } else {
            setLastError(error);
            emit requestCompleted(command, success, data.toVariantMap(), error);
        }
    } else {
        setLastError(success ? QString() : error);
        emit requestCompleted(command, success, data.toVariantMap(), error);
    }

    processNext();
}

void DaemonClient::setDaemonAvailable(bool available)
{
    if (m_daemonAvailable == available) {
        return;
    }
    m_daemonAvailable = available;
    emit daemonAvailableChanged();
}

void DaemonClient::setBusy(bool busy)
{
    if (m_busy == busy) {
        return;
    }
    m_busy = busy;
    emit busyChanged();
}

void DaemonClient::setLastError(const QString &error)
{
    if (m_lastError == error) {
        return;
    }
    m_lastError = error;
    emit lastErrorChanged();
}

} // namespace Framefork
