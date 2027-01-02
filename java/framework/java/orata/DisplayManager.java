package orata;

import android.util.DisplayMetrics;
import android.view.Display;

/** Bagian {@code IDisplayManager}: satu layar berskala 100% (P2-07). */
final class DisplayManager {
    // shortcut: ukuran tetap. Ukuran dan kepadatan sebenarnya datang dari window (P2-09).
    static final int WIDTH = 1280;
    static final int HEIGHT = 800;

    private DisplayManager() {}

    /** {@code getDisplayInfo}: hanya ada layar 0. */
    static Object info(int id) throws ReflectiveOperationException {
        if (id != Display.DEFAULT_DISPLAY) {
            return null;
        }
        Class<?> type = Class.forName("android.view.DisplayInfo");
        Object info = type.getConstructor().newInstance();
        for (String width : new String[] {"appWidth", "logicalWidth",
                "smallestNominalAppWidth", "largestNominalAppWidth"}) {
            type.getField(width).setInt(info, WIDTH);
        }
        for (String height : new String[] {"appHeight", "logicalHeight",
                "smallestNominalAppHeight", "largestNominalAppHeight"}) {
            type.getField(height).setInt(info, HEIGHT);
        }
        type.getField("logicalDensityDpi").setInt(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("physicalXDpi").setFloat(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("physicalYDpi").setFloat(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("state").setInt(info, Display.STATE_ON);
        type.getField("name").set(info, "OrataPlay");
        return info;
    }
}
