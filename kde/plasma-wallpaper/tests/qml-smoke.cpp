#include <QFile>
#include <QFileDevice>
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QTemporaryDir>
#include <QUrl>

#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>

namespace {

void writeLe32(unsigned char *destination, std::uint32_t value)
{
    for (unsigned int index = 0; index < 4; ++index) {
        destination[index] = static_cast<unsigned char>((value >> (index * 8)) & 0xffU);
    }
}

void writeLe64(unsigned char *destination, std::uint64_t value)
{
    for (unsigned int index = 0; index < 8; ++index) {
        destination[index] = static_cast<unsigned char>((value >> (index * 8)) & 0xffU);
    }
}

bool writeTestFrame(const QString &path)
{
    std::array<unsigned char, 32> header {};
    constexpr char magic[8] = {'F', 'F', 'R', 'G', 'B', 'A', '0', '1'};
    std::memcpy(header.data(), magic, sizeof(magic));
    writeLe32(header.data() + 8, 1);
    writeLe32(header.data() + 12, 2);
    writeLe32(header.data() + 16, 2);
    writeLe32(header.data() + 20, 8);
    writeLe64(header.data() + 24, 1);

    constexpr std::array<unsigned char, 16> pixels {
        255, 0, 0, 255, 0, 255, 0, 255,
        0, 0, 255, 255, 255, 255, 255, 255,
    };

    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        std::fprintf(stderr, "cannot create synthetic RGBA frame: %s\n", qPrintable(file.errorString()));
        return false;
    }

    const bool complete = file.write(
                              reinterpret_cast<const char *>(header.data()),
                              static_cast<qint64>(header.size()))
                              == static_cast<qint64>(header.size())
                          && file.write(
                                 reinterpret_cast<const char *>(pixels.data()),
                                 static_cast<qint64>(pixels.size()))
                                 == static_cast<qint64>(pixels.size());
    file.close();
    if (!complete) {
        std::fprintf(stderr, "cannot write complete synthetic RGBA frame\n");
        return false;
    }

    return file.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner);
}

} // namespace

int main(int argc, char **argv)
{
    QGuiApplication application(argc, argv);
    if (argc != 2) {
        std::fprintf(stderr, "usage: framefork-kde-qml-smoke PATH_TO_QML\n");
        return 2;
    }

    QTemporaryDir temporaryDirectory;
    if (!temporaryDirectory.isValid()) {
        std::fprintf(stderr, "cannot create a temporary directory for the frame smoke test\n");
        return 1;
    }

    const QString framePath = temporaryDirectory.filePath(QStringLiteral("frame-smoke.ffrgba"));
    if (!writeTestFrame(framePath)) {
        return 1;
    }

    QQmlEngine engine;
    QQmlComponent component(&engine);
    component.loadUrl(QUrl::fromLocalFile(QString::fromLocal8Bit(argv[1])));

    if (component.isError()) {
        for (const auto &error : component.errors()) {
            std::fprintf(stderr, "%s\n", qPrintable(error.toString()));
        }
        return 1;
    }

    QObject *instance = component.create();
    if (instance == nullptr) {
        for (const auto &error : component.errors()) {
            std::fprintf(stderr, "%s\n", qPrintable(error.toString()));
        }
        return 1;
    }

    QObject *frameItem = instance->findChild<QObject *>(QStringLiteral("frameImage"));
    if (frameItem == nullptr) {
        std::fprintf(stderr, "QML FrameImageItem instance was not found\n");
        delete instance;
        return 1;
    }

    if (!frameItem->setProperty("framePath", framePath)) {
        std::fprintf(stderr, "could not set FrameImageItem.framePath\n");
        delete instance;
        return 1;
    }

    if (!frameItem->property("frameAvailable").toBool()) {
        std::fprintf(stderr, "FrameImageItem did not accept the synthetic RGBA frame\n");
        delete instance;
        return 1;
    }

    delete instance;
    return 0;
}
