package orata;

import android.util.DisplayMetrics;
import android.view.Display;

/** Bagian {@code IDisplayManager}: satu layar berskala 100% (P2-07). */
final class DisplayManager {
    /** Ukuran window, berubah lewat {@code Input.resize}. */
    static int width = 360;
    static int height = 640;

    private DisplayManager() {}

    /** {@code getDisplayInfo}: hanya ada layar 0. */
    static Object info(int id) throws ReflectiveOperationException {
        if (id != Display.DEFAULT_DISPLAY) {
            return null;
        }
        Class<?> type = Class.forName("android.view.DisplayInfo");
        Object info = type.getConstructor().newInstance();
        for (String field : new String[] {"appWidth", "logicalWidth",
                "smallestNominalAppWidth", "largestNominalAppWidth"}) {
            type.getField(field).setInt(info, width);
        }
        for (String field : new String[] {"appHeight", "logicalHeight",
                "smallestNominalAppHeight", "largestNominalAppHeight"}) {
            type.getField(field).setInt(info, height);
        }
        type.getField("logicalDensityDpi").setInt(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("physicalXDpi").setFloat(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("physicalYDpi").setFloat(info, DisplayMetrics.DENSITY_DEFAULT);
        type.getField("state").setInt(info, Display.STATE_ON);
        type.getField("name").set(info, "OrataPlay");
        return info;
    }
}
