#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QUrl>

#include <cstdio>

int main(int argc, char **argv)
{
    QGuiApplication application(argc, argv);
    if (argc != 2) {
        std::fprintf(stderr, "usage: framefork-kde-qml-smoke PATH_TO_QML\n");
        return 2;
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

    delete instance;
    return 0;
}
