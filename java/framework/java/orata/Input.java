package orata;

import android.view.inputmethod.InputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.View;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.WindowManager;
import android.view.MotionEvent.PointerCoords;
import android.view.MotionEvent.PointerProperties;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.List;

/**
 * Input di window milik broker, diteruskan ke {@code ViewRootImpl}. Semuanya dipanggil VM dari
 * antrean thread utama.
 */
final class Input {
    private static long downTime;

    private Input() {}

    /**
     * Mouse. Urutannya seperti Android: {@code ACTION_DOWN} lalu {@code ACTION_BUTTON_PRESS},
     * dan {@code ACTION_BUTTON_RELEASE} lalu {@code ACTION_UP}.
     */
    static void pointer(int action, int x, int y, int button, int buttons, int meta)
            throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        if (action == MotionEvent.ACTION_DOWN) {
            // Tombol tambahan selagi yang lain ditekan hanya menjadi BUTTON_PRESS.
            if (buttons == button) {
                downTime = now;
                send(mouse(downTime, now, action, x, y, buttons, meta, 0, 0));
            }
            press(MotionEvent.ACTION_BUTTON_PRESS, x, y, button, buttons, meta, now);
        } else if (action == MotionEvent.ACTION_UP) {
            press(MotionEvent.ACTION_BUTTON_RELEASE, x, y, button, buttons, meta, now);
            if (buttons == 0) {
                send(mouse(downTime, now, action, x, y, buttons, meta, 0, 0));
            }
        } else {
            long down = buttons == 0 ? now : downTime;
            send(mouse(down, now, action, x, y, buttons, meta, 0, 0));
        }
    }

    private static void press(int action, int x, int y, int button, int buttons, int meta,
            long now) throws ReflectiveOperationException {
        MotionEvent event = mouse(downTime, now, action, x, y, buttons, meta, 0, 0);
        MotionEvent.class.getMethod("setActionButton", int.class).invoke(event, button);
        send(event);
    }

    /** Bentuk kursor window host, nomor {@code PointerIcon.TYPE_*}. */
    static native void cursor(int type);

    /** Tombol yang terakhir ditekan, untuk waktu tekan dan hitungan pengulangannya. */
    private static int heldCode;

    private static long heldSince;
    private static int repeats;

    /** {@code code} dan {@code meta} milik {@code KeyEvent}. */
    static void key(boolean down, int code, int meta, int scan, boolean repeat)
            throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        if (down && repeat && code == heldCode) {
            repeats++;
        } else if (down) {
            heldCode = code;
            heldSince = now;
            repeats = 0;
        }
        int action = down ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP;
        send(new KeyEvent(code == heldCode ? heldSince : now, now, action, code,
                down ? repeats : 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, scan, 0,
                InputDevice.SOURCE_KEYBOARD));
    }

    /**
     * Karakter yang diketik, lewat {@code InputConnection} seperti keyboard Android: seleksinya
     * diganti dan kursor diletakkan di belakangnya. View tanpa koneksi mendapat {@code KeyEvent}.
     */
    static void text(int codePoint) throws ReflectiveOperationException {
        String text = new String(Character.toChars(codePoint));
        Object root = root();
        View focus = root == null
                ? null
                : ((View) root.getClass().getMethod("getView").invoke(root)).findFocus();
        InputConnection connection =
                focus == null ? null : focus.onCreateInputConnection(new EditorInfo());
        if (connection == null) {
            send(new KeyEvent(SystemClock.uptimeMillis(), text,
                    KeyCharacterMap.VIRTUAL_KEYBOARD, 0));
        } else {
            connection.commitText(text, 1);
        }
    }

    /** {@code delta} 120 per takik roda. */
    static void scroll(int x, int y, int delta, boolean horizontal, int meta)
            throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        float notches = delta / 120f;
        send(mouse(now, now, MotionEvent.ACTION_SCROLL, x, y, 0, meta,
                horizontal ? 0 : notches, horizontal ? notches : 0));
    }

    private static MotionEvent mouse(long down, long now, int action, int x, int y, int buttons,
            int meta, float vertical, float horizontal) {
        PointerProperties properties = new PointerProperties();
        properties.toolType = MotionEvent.TOOL_TYPE_MOUSE;
        PointerCoords coords = new PointerCoords();
        coords.x = x;
        coords.y = y;
        coords.pressure = buttons == 0 ? 0 : 1;
        coords.setAxisValue(MotionEvent.AXIS_VSCROLL, vertical);
        coords.setAxisValue(MotionEvent.AXIS_HSCROLL, horizontal);
        return MotionEvent.obtain(down, now, action, 1, new PointerProperties[] {properties},
                new PointerCoords[] {coords}, meta, buttons, 1, 1, 0, 0, InputDevice.SOURCE_MOUSE,
                0);
    }

    /** Ukuran window berubah: layar ikut, lalu aplikasi diberi tahu. */
    static void resize(int width, int height) throws ReflectiveOperationException {
        DisplayManager.width = width;
        DisplayManager.height = height;
        ActivityManager.configurationChanged();
    }

    /** Tanpa fokus window, {@code ViewRootImpl} membuang tombol keyboard. */
    static void focus(boolean focused) throws ReflectiveOperationException {
        hasFocus = focused;
        focusedRoot = root();
        if (focusedRoot != null) {
            tell(focusedRoot, focused);
        }
    }

    /** Fokus window Windows, dan window Android yang terakhir diberi tahu. */
    private static boolean hasFocus;

    private static Object focusedRoot;

    private static void tell(Object root, boolean focused) throws ReflectiveOperationException {
        root.getClass().getMethod("windowFocusChanged", boolean.class).invoke(root, focused);
    }

    /** Window teratas, atau null: dialog dan popup ada di belakang daftar. */
    private static Object root() throws ReflectiveOperationException {
        Class<?> type = Class.forName("android.view.WindowManagerGlobal");
        Field field = type.getDeclaredField("mRoots");
        field.setAccessible(true);
        List<?> roots = (List<?>) field.get(type.getMethod("getInstance").invoke(null));
        // shortcut: window teratas yang menerima semuanya, karena posisi window belum dilacak.
        // Pegangan kursor dan sejenisnya dilewati, kalau tidak ia menelan semua input.
        for (int i = roots.size() - 1; i >= 0; i--) {
            Object root = roots.get(i);
            Field attributes = root.getClass().getDeclaredField("mWindowAttributes");
            attributes.setAccessible(true);
            WindowManager.LayoutParams window = (WindowManager.LayoutParams) attributes.get(root);
            boolean helper = window.type >= WindowManager.LayoutParams.FIRST_SUB_WINDOW
                    && window.type <= WindowManager.LayoutParams.LAST_SUB_WINDOW
                    && (window.flags & WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE) != 0;
            if (!helper) {
                return root;
            }
        }
        return null;
    }

    private static void send(InputEvent event) throws ReflectiveOperationException {
        Object root = root();
        if (root != null) {
            // Activity yang dibuat ulang membawa window baru, yang belum tahu ia difokus.
            if (hasFocus && root != focusedRoot) {
                focusedRoot = root;
                tell(root, true);
            }
            // Diproses seketika: teks tidak lewat antrean ini, jadi urutannya harus dijaga.
            Method enqueue = root.getClass().getDeclaredMethod("enqueueInputEvent",
                    InputEvent.class, Class.forName("android.view.InputEventReceiver"),
                    int.class, boolean.class);
            enqueue.setAccessible(true);
            enqueue.invoke(root, event, null, 0, true);
        }
    }
}
