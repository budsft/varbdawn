#include "helpers.h"

#include <QtCore/QCoreApplication>
#include <QtGui/QGuiApplication>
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
}
