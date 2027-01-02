package orata;

import android.view.inputmethod.InputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.View;
import android.graphics.Rect;
import android.os.SystemClock;
import android.text.InputType;
import android.text.Layout;
import android.widget.TextView;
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
        // Selama tombol ditekan, semuanya milik window tempat tekanannya mulai.
        if (action == MotionEvent.ACTION_DOWN && buttons == button
                || action != MotionEvent.ACTION_UP && buttons == 0) {
            target = at(x, y);
        }
        if (target != null) {
            Rect frame = (Rect) field(target, "mWinFrame");
            x -= frame.left;
            y -= frame.top;
        }
        if (action == MotionEvent.ACTION_DOWN) {
            // Tombol tambahan selagi yang lain ditekan hanya menjadi BUTTON_PRESS.
            if (buttons == button) {
                downTime = now;
                send(target, mouse(downTime, now, action, x, y, buttons, meta, 0, 0));
            }
            press(MotionEvent.ACTION_BUTTON_PRESS, x, y, button, buttons, meta, now);
        } else if (action == MotionEvent.ACTION_UP) {
            press(MotionEvent.ACTION_BUTTON_RELEASE, x, y, button, buttons, meta, now);
            if (buttons == 0) {
                send(target, mouse(downTime, now, action, x, y, buttons, meta, 0, 0));
            }
        } else {
            long down = buttons == 0 ? now : downTime;
            send(target, mouse(down, now, action, x, y, buttons, meta, 0, 0));
        }
    }

    /** Window yang menerima pointer selama tombolnya ditekan. */
    private static Object target;

    /**
     * Window teratas di bawah titik itu. Window yang modal terhadap sentuhan (dialog, menu
     * fokus) juga menerima klik di luarnya, supaya bisa menutup diri.
     */
    private static Object at(int x, int y) throws ReflectiveOperationException {
        List<?> roots = roots();
        for (int i = roots.size() - 1; i >= 0; i--) {
            Object root = roots.get(i);
            int flags = ((WindowManager.LayoutParams) field(root, "mWindowAttributes")).flags;
            if ((flags & WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) != 0) {
                continue;
            }
            int modeless = WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                    | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL;
            if (((Rect) field(root, "mWinFrame")).contains(x, y) || (flags & modeless) == 0) {
                return root;
            }
        }
        return null;
    }

    private static void press(int action, int x, int y, int button, int buttons, int meta,
            long now) throws ReflectiveOperationException {
        MotionEvent event = mouse(downTime, now, action, x, y, buttons, meta, 0, 0);
        MotionEvent.class.getMethod("setActionButton", int.class).invoke(event, button);
        send(target, event);
    }

    /** Menyusun semua window yang terlihat menjadi satu frame, yang terbawah dulu. */
    static void compose() throws ReflectiveOperationException {
        List<?> roots = roots();
        int[] layers = new int[roots.size() * 3];
        int count = 0;
        for (Object root : roots) {
            View view = (View) field(root, "mView");
            if (view == null || view.getVisibility() != View.VISIBLE) {
                continue;
            }
            Object surface = field(root, "mSurface");
            Rect frame = (Rect) field(root, "mWinFrame");
            // Surface popup lebih besar daripada window-nya, untuk bayangan.
            Rect insets = (Rect) field(field(root, "mWindowAttributes"), "surfaceInsets");
            layers[count * 3] = (int) (long) (Long) field(surface, "mNativeObject");
            layers[count * 3 + 1] = frame.left - insets.left;
            layers[count * 3 + 2] = frame.top - insets.top;
            count++;
        }
        layers(layers, count);
    }

    private static native void layers(int[] layers, int count);

    private static Object field(Object object, String name) throws ReflectiveOperationException {
        Field field = object.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(object);
    }

    private static List<?> roots() throws ReflectiveOperationException {
        Class<?> type = Class.forName("android.view.WindowManagerGlobal");
        return (List<?>) field(type.getMethod("getInstance").invoke(null), "mRoots");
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
        caret();
    }

    /**
     * Karakter yang diketik tanpa tombolnya, lewat {@code InputConnection} seperti keyboard
     * Android: seleksinya diganti dan kursor diletakkan di belakangnya. View tanpa koneksi
     * mendapat {@code KeyEvent}.
     */
    static void text(int codePoint) throws ReflectiveOperationException {
        commit(new String(Character.toChars(codePoint)));
    }

    /** Teks jadi dari IME; menggantikan teks yang sedang disusun. */
    static void commit(String text) throws ReflectiveOperationException {
        InputConnection connection = connection();
        if (connection == null) {
            send(new KeyEvent(SystemClock.uptimeMillis(), text,
                    KeyCharacterMap.VIRTUAL_KEYBOARD, 0));
        } else {
            connection.commitText(text, 1);
        }
        caret();
    }

    /** Teks yang sedang disusun IME, digambar di kolom teksnya; kosong berarti dibatalkan. */
    static void compose(String text) throws ReflectiveOperationException {
        InputConnection connection = connection();
        if (connection != null) {
            connection.setComposingText(text, 1);
            if (text.isEmpty()) {
                connection.finishComposingText();
            }
            caret();
        }
    }

    private static View connected;
    private static InputConnection connection;

    /** Koneksi view yang difokus; disimpan selama fokusnya tidak pindah. */
    private static InputConnection connection() throws ReflectiveOperationException {
        View focus = focused();
        if (focus != connected) {
            connected = focus;
            connection = focus == null ? null : focus.onCreateInputConnection(new EditorInfo());
        }
        return connection;
    }

    private static View focused() throws ReflectiveOperationException {
        Object root = root();
        return root == null
                ? null
                : ((View) root.getClass().getMethod("getView").invoke(root)).findFocus();
    }

    /** IME hanya untuk kolom teks biasa: tidak untuk angka dan sandi. */
    private static boolean ime;

    /** {@code InputMethodManager} berpindah kolom; {@code null} kalau bukan editor. */
    static void editor(EditorInfo info) throws ReflectiveOperationException {
        int type = info == null ? 0 : info.inputType;
        int variation = type & InputType.TYPE_MASK_VARIATION;
        ime = (type & InputType.TYPE_MASK_CLASS) == InputType.TYPE_CLASS_TEXT
                && variation != InputType.TYPE_TEXT_VARIATION_PASSWORD
                && variation != InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
                && variation != InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
        connected = null;
        caretX = Integer.MIN_VALUE;
        caret();
        if (!ime) {
            textInput(false, 0, 0, 0);
        }
    }

    private static int caretX;
    private static int caretY;

    /** Memberi tahu host letak kursor teks, untuk daftar kandidat IME. */
    private static void caret() throws ReflectiveOperationException {
        View focus = ime ? focused() : null;
        if (!(focus instanceof TextView)) {
            return;
        }
        TextView view = (TextView) focus;
        Layout layout = view.getLayout();
        int at = view.getSelectionEnd();
        int[] origin = new int[2];
        view.getLocationInWindow(origin);
        int x = origin[0];
        int y = origin[1];
        int height = view.getHeight();
        if (layout != null && at >= 0) {
            int line = layout.getLineForOffset(at);
            x += (int) layout.getPrimaryHorizontal(at) + view.getTotalPaddingLeft()
                    - view.getScrollX();
            y += layout.getLineTop(line) + view.getTotalPaddingTop() - view.getScrollY();
            height = layout.getLineBottom(line) - layout.getLineTop(line);
        }
        if (x != caretX || y != caretY) {
            caretX = x;
            caretY = y;
            textInput(true, x, y, height);
        }
    }

    static native void textInput(boolean ime, int x, int y, int height);

    static native void softKeyboard(boolean show);

    /** {@code delta} 120 per takik roda. */
    static void scroll(int x, int y, int delta, boolean horizontal, int meta)
            throws ReflectiveOperationException {
        long now = SystemClock.uptimeMillis();
        float notches = delta / 120f;
        Object under = at(x, y);
        if (under != null) {
            Rect frame = (Rect) field(under, "mWinFrame");
            x -= frame.left;
            y -= frame.top;
        }
        send(under, mouse(now, now, MotionEvent.ACTION_SCROLL, x, y, 0, meta,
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
        if (focused) {
            Services.clipboardFocused();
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
        send(root(), event);
    }

    /** {@code root} null: tidak ada window yang menerimanya. */
    private static void send(Object root, InputEvent event) throws ReflectiveOperationException {
        // Activity yang dibuat ulang membawa window baru, yang belum tahu ia difokus.
        Object keyboard = root();
        if (hasFocus && keyboard != null && keyboard != focusedRoot) {
            focusedRoot = keyboard;
            tell(keyboard, true);
        }
        if (root != null) {
            // Diproses seketika: teks tidak lewat antrean ini, jadi urutannya harus dijaga.
            Method enqueue = root.getClass().getDeclaredMethod("enqueueInputEvent",
                    InputEvent.class, Class.forName("android.view.InputEventReceiver"),
                    int.class, boolean.class);
            enqueue.setAccessible(true);
            enqueue.invoke(root, event, null, 0, true);
        }
    }
}
