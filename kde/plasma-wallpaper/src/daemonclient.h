#pragma once

#include <QByteArray>
#include <QJsonObject>
#include <QObject>
#include <QQueue>
#include <QString>
#include <QTimer>
#include <QVariantMap>

class QLocalSocket;

namespace Framefork {

class DaemonClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString socketPath READ socketPath WRITE setSocketPath NOTIFY socketPathChanged)
    Q_PROPERTY(bool daemonAvailable READ daemonAvailable NOTIFY daemonAvailableChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(QString lastError READ lastError NOTIFY lastErrorChanged)

public:
    explicit DaemonClient(QObject *parent = nullptr);

    [[nodiscard]] QString socketPath() const;
    void setSocketPath(const QString &path);

    [[nodiscard]] bool daemonAvailable() const;
    [[nodiscard]] bool busy() const;
    [[nodiscard]] QString lastError() const;

    Q_INVOKABLE void hello();
    Q_INVOKABLE void registerDisplay(const QString &displayId,
                                     const QString &name,
                                     int x,
                                     int y,
                                     int width,
                                     int height,
                                     double scaleFactor);
    Q_INVOKABLE void unregisterDisplay(const QString &displayId);
    Q_INVOKABLE void setWallpaper(const QString &displayId, const QString &wallpaperId);
    Q_INVOKABLE void setPaused(const QString &displayId, bool paused);
    Q_INVOKABLE void setMasterVolume(double volume);
    Q_INVOKABLE void getStatus();
    Q_INVOKABLE void loadScene(const QString &displayId,
                               const QString &name,
                               int x,
                               int y,
                               int width,
                               int height,
                               double scaleFactor,
                               const QString &scenePath);
    Q_INVOKABLE void stopScene(const QString &displayId);
    Q_INVOKABLE QString framePathForDisplay(const QString &displayId) const;

signals:
    void socketPathChanged();
    void daemonAvailableChanged();
    void busyChanged();
    void lastErrorChanged();
    void requestCompleted(const QString &command,
                          bool success,
                          const QVariantMap &data,
                          const QString &error);

private:
    struct PendingRequest {
        QString commandName;
        QJsonObject command;
    };

    void enqueue(const QString &commandName, const QJsonObject &command);
    void processNext();
    void finishCurrent(bool success,
                       const QJsonObject &data,
                       const QString &error,
                       bool transportFailure = false);
    void setDaemonAvailable(bool available);
    void setBusy(bool busy);
    void setLastError(const QString &error);

    QString m_socketPath;
    QString m_activeCommand;
    quint64 m_nextRequestId = 1;
    quint64 m_activeRequestId = 0;
    QQueue<PendingRequest> m_pending;
    QLocalSocket *m_socket = nullptr;
    QTimer m_timeout;
    QByteArray m_responseBuffer;
    bool m_daemonAvailable = false;
    bool m_busy = false;
    QString m_lastError;
};

} // namespace Framefork
