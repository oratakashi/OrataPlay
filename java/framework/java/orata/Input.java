package orata;

import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.MotionEvent;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.List;

/** Mouse di window milik broker, diteruskan ke {@code ViewRootImpl} sebagai sentuhan. */
final class Input {
    private static long downTime;

    private Input() {}

    /** Dipanggil VM dari antrean thread utama; {@code action} milik {@code MotionEvent}. */
    static void pointer(int action, int x, int y) throws ReflectiveOperationException {
        Class<?> type = Class.forName("android.view.WindowManagerGlobal");
        Field field = type.getDeclaredField("mRoots");
        field.setAccessible(true);
        List<?> roots = (List<?>) field.get(type.getMethod("getInstance").invoke(null));
        if (roots.isEmpty()) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        if (action == MotionEvent.ACTION_DOWN) {
            downTime = now;
        }
        MotionEvent event = MotionEvent.obtain(downTime, now, action, x, y, 0);
        event.setSource(InputDevice.SOURCE_TOUCHSCREEN);
        // Window teratas: dialog dan popup ada di belakang daftar.
        Object root = roots.get(roots.size() - 1);
        Method enqueue = root.getClass().getDeclaredMethod("enqueueInputEvent", InputEvent.class);
        enqueue.setAccessible(true);
        enqueue.invoke(root, event);
    }
}
