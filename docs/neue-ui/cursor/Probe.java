import java.awt.*;
import java.awt.geom.*;
import java.awt.image.*;
import javax.swing.*;

/** Draws the triangle as NeueCursor.jvm.kt does (paper, 1 dp ink edge, tip the hotspot) and sets it on a window. */
public class Probe {
    public static void main(String[] a) throws Exception {
        boolean aa = a.length > 0 && a[0].equals("aa");
        boolean half = a.length > 1 && a[1].equals("half");
        Toolkit t = Toolkit.getDefaultToolkit();
        Dimension best = t.getBestCursorSize(24, 24);
        System.out.println("best " + best.width + "x" + best.height + " colors " + t.getMaximumCursorColors());
        double k = 1.0;
        BufferedImage img = new BufferedImage(best.width, best.height, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = img.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, aa ? RenderingHints.VALUE_ANTIALIAS_ON : RenderingHints.VALUE_ANTIALIAS_OFF);
        g.translate(1, 1); g.scale(k, k);
        double ang = Math.toRadians(20), ax = Math.sin(ang), ay = Math.cos(ang), bx = ay, by = -ax;
        float mx = (float)(ax * 16), my = (float)(ay * 16), h = 5.5f;
        Path2D.Float p = new Path2D.Float();
        p.moveTo(0, 0); p.lineTo(mx + bx * h, my + by * h); p.lineTo(mx - bx * h, my - by * h); p.closePath();
        if (half) g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.5f));
        g.setColor(Color.WHITE); g.fill(p);
        g.setColor(Color.BLACK); g.setStroke(new BasicStroke(1f)); g.draw(p);
        g.dispose();
        if (a.length > 1 && a[1].equals("dither")) for (int y = 0; y < img.getHeight(); y++) for (int x = 0; x < img.getWidth(); x++) if ((x + y) % 2 == 1) img.setRGB(x, y, 0);
        Cursor c = t.createCustomCursor(img, new Point(1, 1), "neue-ui");
        JFrame f = new JFrame("probe");
        f.getContentPane().setBackground(new Color(0x808080));
        f.setUndecorated(true); f.setBounds(0, 0, 200, 200); f.setCursor(c); f.setVisible(true);
        Thread.sleep(800);
        new Robot().mouseMove(100, 100);
        Thread.sleep(800);
        System.out.println("ready"); System.out.flush();
        Thread.sleep(4000);
        System.exit(0);
    }
}
