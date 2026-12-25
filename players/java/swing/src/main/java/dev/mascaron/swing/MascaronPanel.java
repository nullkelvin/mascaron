package dev.mascaron.swing;

import dev.mascaron.Player;
import java.awt.*;
import java.awt.geom.AffineTransform;
import java.awt.image.*;
import javax.swing.*;

/** A Swing component that shows a face and keeps it moving. Tell the player what to do from the event thread. */
public class MascaronPanel extends JComponent {
    private final Player player;
    private final Timer timer = new Timer(16, e -> { tick(); repaint(); });
    private BufferedImage image;
    private long last;

    public MascaronPanel(Player player) { this.player = player; setPreferredSize(new Dimension(480, 480)); }

    @Override public void addNotify() { super.addNotify(); last = 0; timer.start(); }
    @Override public void removeNotify() { timer.stop(); super.removeNotify(); }

    private void tick() {
        long now = System.nanoTime();
        player.step(last == 0 ? 0.016 : Math.min(0.05, (now - last) / 1e9));
        last = now;
    }

    @Override protected void paintComponent(Graphics g) {
        Graphics2D g2 = (Graphics2D) g.create();
        AffineTransform t = g2.getTransform();   // sharp on high-resolution screens
        int w = Math.max(1, (int) Math.round(getWidth() * t.getScaleX())), h = Math.max(1, (int) Math.round(getHeight() * t.getScaleY()));
        if (image == null || image.getWidth() != w || image.getHeight() != h) image = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB_PRE);
        player.paint(w, h, ((DataBufferInt) image.getRaster().getDataBuffer()).getData());
        g2.drawImage(image, 0, 0, getWidth(), getHeight(), null);
        g2.dispose();
    }
}
