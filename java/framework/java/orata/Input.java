package orata;

import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.MotionEvent.PointerCoords;
import android.view.MotionEvent.PointerProperties;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.List;

/**
 * Input di window milik broker, diteruskan ke {@code ViewRootImpl}. Semuanya dipanggil VM dari
 * antrean thread utama. Mouse kiri menjadi sentuhan.
 */
final class Input {
    private static long downTime;

    private Input() {}

    /** {@code action} milik {@code MotionEvent}. */
    static void pointer(int action, int x, int y) throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        if (action == MotionEvent.ACTION_DOWN) {
            downTime = now;
        }
        MotionEvent event = MotionEvent.obtain(downTime, now, action, x, y, 0);
        event.setSource(InputDevice.SOURCE_TOUCHSCREEN);
        send(event);
    }

    /** {@code code} dan {@code meta} milik {@code KeyEvent}. */
    static void key(boolean down, int code, int meta) throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        int action = down ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP;
        send(new KeyEvent(now, now, action, code, 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0,
                InputDevice.SOURCE_KEYBOARD));
    }

    /** Karakter yang diketik, disisipkan {@code KeyListener} milik view yang fokus. */
    static void text(int codePoint) throws ReflectiveOperationException {
        send(new KeyEvent(SystemClock.uptimeMillis(), new String(Character.toChars(codePoint)),
                KeyCharacterMap.VIRTUAL_KEYBOARD, 0));
    }

    /** {@code delta} 120 per takik roda. */
    static void scroll(int x, int y, int delta) throws ReflectiveOperationException {
        PointerProperties properties = new PointerProperties();
        properties.toolType = MotionEvent.TOOL_TYPE_MOUSE;
        PointerCoords coords = new PointerCoords();
        coords.x = x;
        coords.y = y;
        coords.setAxisValue(MotionEvent.AXIS_VSCROLL, delta / 120f);
        long now = SystemClock.uptimeMillis();
        send(MotionEvent.obtain(now, now, MotionEvent.ACTION_SCROLL, 1,
                new PointerProperties[] {properties}, new PointerCoords[] {coords}, 0, 0, 1, 1,
                0, 0, InputDevice.SOURCE_MOUSE, 0));
    }

    /** Ukuran window berubah: layar ikut, lalu aplikasi diberi tahu. */
    static void resize(int width, int height) throws ReflectiveOperationException {
        DisplayManager.width = width;
        DisplayManager.height = height;
        ActivityManager.configurationChanged();
    }

    /** Tanpa fokus window, {@code ViewRootImpl} membuang tombol keyboard. */
    static void focus(boolean focused) throws ReflectiveOperationException {
        Object root = root();
        if (root != null) {
            Method changed = root.getClass().getMethod("windowFocusChanged", boolean.class);
            changed.invoke(root, focused);
        }
    }

    /** Window teratas, atau null: dialog dan popup ada di belakang daftar. */
    private static Object root() throws ReflectiveOperationException {
        Class<?> type = Class.forName("android.view.WindowManagerGlobal");
        Field field = type.getDeclaredField("mRoots");
        field.setAccessible(true);
        List<?> roots = (List<?>) field.get(type.getMethod("getInstance").invoke(null));
        return roots.isEmpty() ? null : roots.get(roots.size() - 1);
    }

    private static void send(InputEvent event) throws ReflectiveOperationException {
        Object root = root();
        if (root != null) {
            Method enqueue =
                    root.getClass().getDeclaredMethod("enqueueInputEvent", InputEvent.class);
            enqueue.setAccessible(true);
            enqueue.invoke(root, event);
        }
    }
}
