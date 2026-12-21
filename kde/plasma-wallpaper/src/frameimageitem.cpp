#include "frameimageitem.h"

#include <QByteArray>
#include <QFile>
#include <QPainter>
#include <QMutexLocker>

#include <array>
#include <cerrno>
#include <cstdint>
#include <cstring>

#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>

namespace {
constexpr std::size_t kHeaderBytes = 32;
constexpr std::uint32_t kFrameFormatVersion = 1;
constexpr std::uint64_t kMaxFrameBytes = 128ULL * 1024ULL * 1024ULL;
constexpr char kFrameMagic[8] = {'F', 'F', 'R', 'G', 'B', 'A', '0', '1'};

std::uint32_t readLe32(const unsigned char *data)
{
    return static_cast<std::uint32_t>(data[0])
           | (static_cast<std::uint32_t>(data[1]) << 8)
           | (static_cast<std::uint32_t>(data[2]) << 16)
           | (static_cast<std::uint32_t>(data[3]) << 24);
}

std::uint64_t readLe64(const unsigned char *data)
{
    std::uint64_t value = 0;
    for (unsigned int index = 0; index < 8; ++index) {
        value |= static_cast<std::uint64_t>(data[index]) << (index * 8);
    }
    return value;
}

bool readFully(int fd, unsigned char *buffer, std::size_t length)
{
    std::size_t offset = 0;
    while (offset < length) {
        const ssize_t count = ::read(fd, buffer + offset, length - offset);
        if (count < 0 && errno == EINTR) {
            continue;
        }
        if (count <= 0) {
            return false;
        }
        offset += static_cast<std::size_t>(count);
    }
    return true;
}

class LockedFile final {
public:
    explicit LockedFile(int fd)
        : m_fd(fd)
    {
        m_locked = (::flock(m_fd, LOCK_SH | LOCK_NB) == 0);
    }

    ~LockedFile()
    {
        if (m_locked) {
            (void)::flock(m_fd, LOCK_UN);
        }
        if (m_fd >= 0) {
            (void)::close(m_fd);
        }
    }

    [[nodiscard]] bool locked() const { return m_locked; }

private:
    int m_fd = -1;
    bool m_locked = false;
};
} // namespace

namespace Framefork {

FrameImageItem::FrameImageItem(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
    m_pollTimer.setInterval(33);
    connect(&m_pollTimer, &QTimer::timeout, this, [this]() { refreshFrame(); });
    m_pollTimer.start();
}

QString FrameImageItem::framePath() const
{
    return m_framePath;
}

void FrameImageItem::setFramePath(const QString &path)
{
    const QString cleanedPath = path.trimmed();
    if (m_framePath == cleanedPath) {
        return;
    }
    m_framePath = cleanedPath;
    m_lastSequence = 0;
    clearFrame();
    emit framePathChanged();
    refreshFrame();
}

bool FrameImageItem::frameAvailable() const
{
    return m_frameAvailable;
}

void FrameImageItem::paint(QPainter *painter)
{
    QImage image;
    {
        QMutexLocker lock(&m_imageMutex);
        image = m_image;
    }
    if (!image.isNull()) {
        painter->drawImage(boundingRect(), image);
    }
}

void FrameImageItem::refreshFrame()
{
    if (m_framePath.isEmpty()) {
        clearFrame();
        return;
    }

    const QByteArray encodedPath = QFile::encodeName(m_framePath);
    const int fd = ::open(
        encodedPath.constData(), O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
    if (fd < 0) {
        if (errno == ENOENT) {
            m_lastSequence = 0;
            clearFrame();
        }
        return;
    }

    LockedFile lockedFile(fd);
    if (!lockedFile.locked()) {
        return;
    }

    struct stat fileInfo {};
    if (::fstat(fd, &fileInfo) != 0 || !S_ISREG(fileInfo.st_mode)
        || fileInfo.st_size < static_cast<off_t>(kHeaderBytes)) {
        clearFrame();
        return;
    }

    std::array<unsigned char, kHeaderBytes> header {};
    if (!readFully(fd, header.data(), header.size())) {
        clearFrame();
        return;
    }

    if (std::memcmp(header.data(), kFrameMagic, sizeof(kFrameMagic)) != 0
        || readLe32(header.data() + 8) != kFrameFormatVersion) {
        clearFrame();
        return;
    }

    const std::uint32_t width = readLe32(header.data() + 12);
    const std::uint32_t height = readLe32(header.data() + 16);
    const std::uint32_t stride = readLe32(header.data() + 20);
    const std::uint64_t sequence = readLe64(header.data() + 24);
    const std::uint64_t payloadBytes = static_cast<std::uint64_t>(stride) * height;

    if (width == 0 || height == 0 || width > 8192 || height > 8192
        || stride != width * 4U || payloadBytes == 0 || payloadBytes > kMaxFrameBytes
        || static_cast<std::uint64_t>(fileInfo.st_size)
               < kHeaderBytes + payloadBytes) {
        clearFrame();
        return;
    }

    if (sequence == 0 || sequence <= m_lastSequence) {
        return;
    }

    QByteArray pixels;
    pixels.resize(static_cast<qsizetype>(payloadBytes));
    if (!readFully(fd, reinterpret_cast<unsigned char *>(pixels.data()),
                   static_cast<std::size_t>(payloadBytes))) {
        clearFrame();
        return;
    }

    QImage image(reinterpret_cast<const uchar *>(pixels.constData()),
                 static_cast<int>(width),
                 static_cast<int>(height),
                 static_cast<int>(stride),
                 QImage::Format_RGBA8888);
    if (image.isNull()) {
        clearFrame();
        return;
    }

    // Copy before releasing the file lock; the renderer may publish the next frame
    // immediately after this read completes.
    {
        QMutexLocker lock(&m_imageMutex);
        m_image = image.copy();
    }
    m_lastSequence = sequence;
    setFrameAvailable(true);
    update();
}

void FrameImageItem::setFrameAvailable(bool available)
{
    if (m_frameAvailable == available) {
        return;
    }
    m_frameAvailable = available;
    emit frameAvailableChanged();
}

void FrameImageItem::clearFrame()
{
    bool hadImage = false;
    {
        QMutexLocker lock(&m_imageMutex);
        hadImage = !m_image.isNull();
        m_image = QImage();
    }
    setFrameAvailable(false);
    if (hadImage) {
        update();
    }
}

} // namespace Framefork
