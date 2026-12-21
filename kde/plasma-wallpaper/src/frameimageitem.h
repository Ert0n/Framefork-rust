#pragma once

#include <QImage>
#include <QMutex>
#include <QQuickPaintedItem>
#include <QString>
#include <QTimer>

namespace Framefork {

class FrameImageItem : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QString framePath READ framePath WRITE setFramePath NOTIFY framePathChanged)
    Q_PROPERTY(bool frameAvailable READ frameAvailable NOTIFY frameAvailableChanged)

public:
    explicit FrameImageItem(QQuickItem *parent = nullptr);

    [[nodiscard]] QString framePath() const;
    void setFramePath(const QString &path);

    [[nodiscard]] bool frameAvailable() const;

    void paint(QPainter *painter) override;

signals:
    void framePathChanged();
    void frameAvailableChanged();

private:
    void refreshFrame();
    void setFrameAvailable(bool available);
    void clearFrame();

    QString m_framePath;
    QImage m_image;
    QMutex m_imageMutex;
    QTimer m_pollTimer;
    quint64 m_lastSequence = 0;
    bool m_frameAvailable = false;
};

} // namespace Framefork
