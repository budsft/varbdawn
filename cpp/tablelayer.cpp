#include "tablelayer.h"

#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRectangleNode>
#include <QtQuick/QSGTextNode>

TableLayer::TableLayer(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents);
}

void TableLayer::setMd(MdEditor *md)
{
    if (m_md == md)
        return;
    if (m_md)
        disconnect(m_md, nullptr, this, nullptr);
    m_md = md;
    if (m_md)
        connect(m_md, &MdEditor::tablesChanged, this, &QQuickItem::update);
    emit mdChanged();
    update();
}

void TableLayer::setLineColor(const QColor &c)
{
    if (m_lineColor == c)
        return;
    m_lineColor = c;
    emit lineColorChanged();
    update();
}

QSGNode *TableLayer::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    delete old;
    if (!m_md || !window())
        return nullptr;
    const MdEditor::TableDrawing &d = m_md->tableDrawing();
    if (d.lines.isEmpty())
        return nullptr;
    auto *root = new QSGNode;
    for (const QRectF &r : d.lines) {
        QSGRectangleNode *n = window()->createRectangleNode();
        n->setRect(r);
        n->setColor(m_lineColor);
        root->appendChildNode(n);
    }
    if (!d.cells.isEmpty()) {
        QSGTextNode *n = window()->createTextNode();
        n->setColor(m_md->textColor());
        switch (QQuickWindow::textRenderType()) { // what the TextEdit uses
        case QQuickWindow::NativeTextRendering:
            n->setRenderType(QSGTextNode::NativeRendering);
            break;
        case QQuickWindow::CurveTextRendering:
            n->setRenderType(QSGTextNode::CurveRendering);
            break;
        default:
            n->setRenderType(QSGTextNode::QtRendering);
        }
        for (const auto &[pos, cell] : d.cells)
            n->addTextLayout(pos, &cell->layout);
        root->appendChildNode(n);
    }
    return root;
}
