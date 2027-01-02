package orata;

import android.content.res.Configuration;
import android.graphics.Rect;
import java.lang.reflect.Method;

/** Bagian {@code IWindowSession}: satu window seukuran layar, milik broker (P2-09). */
final class WindowSession {
    private WindowSession() {}

    /** Mengisi {@code WindowRelayoutResult} di antara {@code arguments}, kalau ada. */
    static void frames(Object[] arguments) throws ReflectiveOperationException {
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
            for (String name : new String[] {"frame", "displayFrame", "parentFrame"}) {
                Rect rect = (Rect) frames.getClass().getField(name).get(frames);
                rect.set(0, 0, DisplayManager.width, DisplayManager.height);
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
