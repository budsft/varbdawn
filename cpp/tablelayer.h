#pragma once

#include "mdeditor.h"

#include <QtQuick/QQuickItem>

/// Draws what the TextEdit can't show of the tables in view: the lines of the
/// grid, and the cells of rows that need more than one line of text.
class TableLayer : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT

    Q_PROPERTY(MdEditor *md READ md WRITE setMd NOTIFY mdChanged)
    Q_PROPERTY(QColor lineColor READ lineColor WRITE setLineColor NOTIFY lineColorChanged)

public:
    explicit TableLayer(QQuickItem *parent = nullptr);
    MdEditor *md() const { return m_md; }
    void setMd(MdEditor *md);
    QColor lineColor() const { return m_lineColor; }
    void setLineColor(const QColor &c);

signals:
    void mdChanged();
    void lineColorChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;

private:
    QPointer<MdEditor> m_md;
    QColor m_lineColor;
};
