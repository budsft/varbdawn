#include "helpers.h"

#include <QtCore/QCoreApplication>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtQuick/QQuickWindow>

void app_prepare()
{
    // Rounded, frameless windows need a translucent surface.
    QQuickWindow::setDefaultAlphaBuffer(true);
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
        qputenv("QT_QUICK_CONTROLS_STYLE", "org.kde.desktop");
}

void app_setup()
{
    QCoreApplication::setApplicationName(QStringLiteral("varbdawn"));
    QCoreApplication::setOrganizationName(QStringLiteral("varbdawn"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("varbdawn"));
    QGuiApplication::setDesktopFileName(QStringLiteral("varbdawn"));
    // The installed hicolor icon, or the copy built into the binary.
    QGuiApplication::setWindowIcon(QIcon::fromTheme(
        QStringLiteral("varbdawn"), QIcon(QStringLiteral(":/qt/qml/Varbdawn/assets/icons/varbdawn.svg"))));
}
