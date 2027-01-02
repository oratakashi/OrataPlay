package orata;

import android.content.res.Configuration;
import android.graphics.Rect;
import android.view.Gravity;
import android.view.WindowManager;
import java.lang.reflect.Method;

/** Bagian {@code IWindowSession}: satu window seukuran layar, milik broker (P2-09). */
final class WindowSession {
    private WindowSession() {}

    /**
     * Mengisi {@code WindowRelayoutResult} di antara {@code arguments}, kalau ada. Window yang
     * tidak mengisi layar (menu, dialog) ditempatkan menurut gravity-nya.
     */
    static void frames(Object[] arguments) throws ReflectiveOperationException {
        WindowManager.LayoutParams window = null;
        int width = 0;
        int height = 0;
        for (int i = 0; i < arguments.length; i++) {
            if (arguments[i] instanceof WindowManager.LayoutParams) {
                window = (WindowManager.LayoutParams) arguments[i];
                // `relayout`: ukuran yang diminta menyusul attribute-nya.
                if (i + 2 < arguments.length && arguments[i + 1] instanceof Integer
                        && arguments[i + 2] instanceof Integer) {
                    width = (Integer) arguments[i + 1];
                    height = (Integer) arguments[i + 2];
                }
            }
        }
        for (Object argument : arguments) {
            if (argument == null
                    || !argument.getClass().getName().equals("android.view.WindowRelayoutResult")) {
                continue;
            }
            Object merged = argument.getClass().getField("mergedConfiguration").get(argument);
            merged.getClass()
                    .getMethod("setConfiguration", Configuration.class, Configuration.class)
                    .invoke(merged, ActivityManager.configuration(), new Configuration());
            Object frames = argument.getClass().getField("frames").get(argument);
            Rect screen = new Rect(0, 0, DisplayManager.width, DisplayManager.height);
            for (String name : new String[] {"frame", "displayFrame", "parentFrame"}) {
                ((Rect) frames.getClass().getField(name).get(frames)).set(screen);
            }
            if (window != null && width > 0 && height > 0) {
                Rect frame = (Rect) frames.getClass().getField("frame").get(frames);
                Gravity.apply(window.gravity, width, height, screen, window.x, window.y, frame);
                Gravity.applyDisplay(window.gravity, screen, frame);
            }
        }
    }

    /** Nilai balik method {@code IWindowSession}, atau null kalau belum ada. */
    static Object call(Method method, Object[] arguments) throws ReflectiveOperationException {
        switch (method.getName()) {
            case "addToDisplay":
            case "addToDisplayAsUser":
                frames(arguments);
                // Dalam mode sentuh, dan terlihat.
                return 1 | 2;
            case "relayout":
            case "relayout2":
                frames(arguments);
                return 0;
            default:
                return null;
        }
    }
}
